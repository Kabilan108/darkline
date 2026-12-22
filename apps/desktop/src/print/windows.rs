//! Windows: the system's print dialog, and the job drawn into the printer by our renderer.
//!
//! Windows gives an app no way to hand a PDF to its spooler: a job is GDI or XPS drawing. So the
//! print-ready PDF (`reader_ops::print`, the dialog's pages laid out on its paper by core's
//! `place`) is rendered by our renderer a band at a time at the printer's resolution (at most
//! 600 dpi, 150 for a document that allows only low quality; in grey when the printer is set to
//! black and white). Each band goes into the job as a PNG on an XPS page (`modern.rs`), or with
//! the classic dialog to the printer's device context with StretchDIBits, as Chrome's and
//! SumatraPDF's classic paths do. Every driver prints bitmaps the same way, so the page looks as
//! it does on screen.
//!
//! The dialog is Windows 11's (`modern.rs`), which previews our pages and takes them as XPS. Where
//! it can't show, it's the classic `PrintDlgEx` and GDI. Both run on a thread of their own,
//! parented to the window, so the window keeps drawing. With the classic one the driver applies
//! copies and collation (`PD_USEDEVMODECOPIESANDCOLLATE`), two-sided, the tray and colour from the
//! dialog's DEVMODE; we apply the pages and the layout.

mod modern;

use super::{Event, Events, Failure, Job, PrintPath};
use reader_core::{CancelToken, Document, PixelRect, RenderRequest};
use reader_i18n::t;
use reader_ops::print::{LOW_QUALITY_DPI, PrintOptions, PrintPermission, Sheet};
use rune::raw_window_handle::RawWindowHandle;
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{GetLastError, HGLOBAL, HWND, SetLastError};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DM_COLOR, DM_ORIENTATION, DMORIENT_LANDSCAPE, DMORIENT_PORTRAIT, DMCOLOR_MONOCHROME, DEVMODEW, DeleteDC, GetDeviceCaps, HALFTONE, HDC,
    HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, RGBQUAD, SRCCOPY, SetBrushOrgEx, SetStretchBltMode,
    StretchDIBits, VERTRES,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Controls::Dialogs::{
    PD_CURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT, PD_RETURNDC, PD_SELECTION, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PRINTPAGERANGE,
    PD_RETURNDEFAULT, PRINTDLGW, PrintDlgW, PrintDlgExW, START_PAGE_GENERAL,
};

/// The most the printer gets: past it a bitmap only grows the spool (A4 at 600 dpi is 35 Mpx).
const MAX_DPI: f32 = 600.0;
/// Pixels rendered and sent at once.
const BAND_BYTES: usize = 16 << 20;
const ERROR_CANCELLED: u32 = 1223;

/// The dialog's last printer and its settings (DEVMODE, DEVNAMES), offered again next time.
static LAST: Mutex<(usize, usize)> = Mutex::new((0, 0));

pub struct Dialog;

impl PrintPath for Dialog {
    fn print(&self, job: Job, window: Option<&rune::WindowHandle>, events: Events) {
        let owner = window.and_then(|w| w.with_raw_handle(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
            _ => None,
        }).ok().flatten()).unwrap_or(0);
        let _ = std::thread::Builder::new().name("print-dialog".into()).spawn(move || {
            // The dialog and the drivers' own pages want a single-threaded apartment.
            // SAFETY: initialises COM for this thread only, which ends with the job.
            #[allow(unsafe_code)]
            unsafe {
                CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32)
            };
            let path = job.path.clone();
            let e = match run(job, owner) {
                Ok(()) => Event::Done,
                Err(e) => Event::Failed(Failure::new(t::print_failed(), e, &path)),
            };
            events.send(e);
        });
    }
}

/// Where the job goes: the printer's device context, its pages, and whether it prints in grey.
struct Target {
    dc: HDC,
    can_choose: bool,
    pages: Vec<usize>,
    grey: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn run(mut job: Job, owner: isize) -> Result<(), String> {
    match modern::show(job, owner) {
        modern::Shown::Done(r) => return r,
        modern::Shown::Unavailable(j, why) => {
            super::trace(&format!("print: no Windows 11 dialog ({why}), the classic one"));
            job = *j;
        }
    }
    let Some(target) = dialog(&job, owner)? else {
        super::trace("print dialog cancelled");
        return Ok(());
    };
    let r = draw(&job, &target);
    // SAFETY: the device context the dialog made, not used after this.
    #[allow(unsafe_code)]
    unsafe {
        DeleteDC(target.dc)
    };
    r
}

/// The print dialog over the window: `None` when it's cancelled.
#[allow(unsafe_code)]
fn dialog(job: &Job, owner: isize) -> Result<Option<Target>, String> {
    let n = job.doc.page_count().max(1);
    let mut ranges = [PRINTPAGERANGE { nFromPage: 0, nToPage: 0 }; 32];
    let (mut mode, mut names) = *LAST.lock().unwrap();
    if mode == 0 && names == 0 {
        // Ask for the driver's own DEVMODE (including its private tail) without
        // showing a dialog. Never change printer defaults or reset the returned DC.
        let mut defaults = PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, Flags: PD_RETURNDEFAULT, ..Default::default() };
        // SAFETY: empty input handles; on success the caller owns both returned handles.
        if unsafe { PrintDlgW(&mut defaults) } != 0 {
            mode = defaults.hDevMode as usize;
            names = defaults.hDevNames as usize;
            *LAST.lock().unwrap() = (mode, names);
        }
    }
    driver_settings(mode as HGLOBAL, Some(job.layout.landscape));
    // SAFETY: an all-zero PRINTDLGEXW is its documented empty state; the fields set below.
    let mut pd: PRINTDLGEXW = unsafe { std::mem::zeroed() };
    pd.lStructSize = size_of::<PRINTDLGEXW>() as u32;
    pd.hwndOwner = owner as HWND;
    pd.hDevMode = mode as HGLOBAL;
    pd.hDevNames = names as HGLOBAL;
    // Two pages selected or more (`print::source`): the dialog offers Selection and starts on it.
    pd.Flags = PD_RETURNDC | PD_USEDEVMODECOPIESANDCOLLATE | if job.selected.is_empty() { PD_NOSELECTION } else { PD_SELECTION };
    pd.nMaxPageRanges = ranges.len() as u32;
    pd.lpPageRanges = ranges.as_mut_ptr();
    pd.nMinPage = 1;
    pd.nMaxPage = n as u32;
    pd.nCopies = 1;
    pd.nStartPage = START_PAGE_GENERAL;
    // SAFETY: `pd` and `ranges` outlive the call; the dialog is modal to `owner`.
    let hr = unsafe { PrintDlgExW(&mut pd) };
    if hr < 0 {
        // A failed dialog sets no result: the pair offered next time is left as it was, never
        // overwritten with handles the dialog didn't return.
        return Err(format!("the print dialog failed (0x{:08x})", hr as u32));
    }
    // The dialog may have replaced them: what it hands back is what's offered next time.
    *LAST.lock().unwrap() = (pd.hDevMode as usize, pd.hDevNames as usize);
    if pd.dwResultAction != PD_RESULT_PRINT {
        if !pd.hDC.is_null() {
            // SAFETY: the dialog's device context, unused.
            unsafe { DeleteDC(pd.hDC) };
        }
        return Ok(None);
    }
    let pages = if pd.Flags & PD_PAGENUMS != 0 {
        ranges[..pd.nPageRanges as usize].iter().flat_map(|r| (r.nFromPage.max(1) as usize - 1)..(r.nToPage as usize).min(n)).collect()
    } else if pd.Flags & PD_CURRENTPAGE != 0 {
        vec![job.current.min(n - 1)]
    } else if pd.Flags & PD_SELECTION != 0 {
        job.selected.clone()
    } else {
        (0..n).collect()
    };
    // The person can switch printers in the dialog. Only the returned
    // DEVMODE says whether the final printer offered an orientation choice.
    let (can_choose, grey) = driver_settings(pd.hDevMode, None);
    Ok(Some(Target { dc: pd.hDC, can_choose, pages, grey }))
}

/// Seed orientation only on input. Read orientation support and colour on output.
#[allow(unsafe_code)]
fn driver_settings(mode: HGLOBAL, seed: Option<bool>) -> (bool, bool) {
    if mode.is_null() {
        return (false, false);
    }
    // SAFETY: a printer DEVMODEW from the common dialog; access only while locked.
    unsafe {
        let dm = GlobalLock(mode).cast::<DEVMODEW>();
        if dm.is_null() {
            return (false, false);
        }
        let supported = (*dm).dmFields & DM_ORIENTATION != 0;
        if supported && let Some(landscape) = seed {
            (*dm).Anonymous1.Anonymous1.dmOrientation = if landscape { DMORIENT_LANDSCAPE } else { DMORIENT_PORTRAIT } as i16;
        }
        let grey = (*dm).dmFields & DM_COLOR != 0 && (*dm).dmColor == DMCOLOR_MONOCHROME;
        GlobalUnlock(mode);
        (supported, grey)
    }
}

/// A printer's paper as a sheet, its printable area within the margins, and its resolution.
#[allow(unsafe_code)]
fn paper(dc: HDC) -> (Sheet, f32) {
    // SAFETY: a printer's device context.
    let cap = |i: u32| unsafe { GetDeviceCaps(dc, i as _) };
    let (dpi_x, dpi_y) = (cap(LOGPIXELSX).max(1), cap(LOGPIXELSY).max(1));
    let (phys_w, phys_h) = (cap(PHYSICALWIDTH), cap(PHYSICALHEIGHT));
    let (off_x, off_y, res_w, res_h) = (cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY), cap(HORZRES), cap(VERTRES));
    let pt = |px: i32, dpi: i32| px as f64 * 72.0 / dpi as f64;
    let mut sheet = Sheet::new(pt(phys_w, dpi_x), pt(phys_h, dpi_y));
    sheet.margins = [pt(off_x, dpi_x), pt(off_y, dpi_y), pt(phys_w - off_x - res_w, dpi_x), pt(phys_h - off_y - res_h, dpi_y)];
    (sheet, dpi_x.max(dpi_y) as f32)
}

/// Lay the pages out on the printer's paper, write the print-ready PDF and draw its sheets.
#[allow(unsafe_code)]
fn draw(job: &Job, target: &Target) -> Result<(), String> {
    let dc = target.dc;
    // SAFETY: a printer's device context.
    let cap = |i: u32| unsafe { GetDeviceCaps(dc, i as _) };
    let (dpi_x, dpi_y) = (cap(LOGPIXELSX).max(1), cap(LOGPIXELSY).max(1));
    let (phys_w, phys_h) = (cap(PHYSICALWIDTH), cap(PHYSICALHEIGHT));
    let (off_x, off_y) = (cap(PHYSICALOFFSETX), cap(PHYSICALOFFSETY));
    let sheet = job.layout.sheet(paper(dc).0, target.can_choose);
    let options = PrintOptions { pages: target.pages.clone(), markups: true, sheet: Some(sheet), as_image: None, drawn_by_us: true };
    let low = job.permission == PrintPermission::LowQuality;
    let dpi = (dpi_x.max(dpi_y) as f32).min(if low { LOW_QUALITY_DPI } else { MAX_DPI });
    super::trace(&format!(
        "print job: {} pages on {:.0}x{:.0} pt at {dpi} dpi (printer {dpi_x}x{dpi_y} dpi, margins {:?}){}",
        options.pages.len(),
        sheet.width,
        sheet.height,
        sheet.margins.map(|m| m.round()),
        if target.grey { ", grey" } else { "" }
    ));
    let handoff = super::prepare(&job.doc, &options)?;
    let sheets = Document::open(handoff.path()).map_err(|e| reader_log::chain(&e));
    let r = sheets.and_then(|sheets| {
        let title = wide(&job.title);
        let doc_info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: title.as_ptr(),
            lpszOutput: std::ptr::null(),
            lpszDatatype: std::ptr::null(),
            fwType: 0,
        };
        // SAFETY: `doc_info`'s strings outlive the call. The last error is cleared first so the
        // check below reads this call's failure, not a stale one that could pass for a cancel.
        unsafe { SetLastError(0) };
        if unsafe { StartDocW(dc, &doc_info) } <= 0 {
            // Microsoft Print to PDF's "Save as" cancelled is a cancelled job, not a failure.
            let e = unsafe { GetLastError() };
            return if e == ERROR_CANCELLED { Ok(()) } else { Err(format!("the printer refused the job ({e})")) };
        }
        let t0 = rune::time::now();
        let mut spent = [0.0f64; 3];
        let device = Device { dc, dpi, paper: (phys_w, phys_h), offset: (off_x, off_y), grey: target.grey };
        let r = (0..sheets.page_count()).try_for_each(|i| sheet_page(&sheets, i, &device, &mut spent));
        // SAFETY: the document StartDoc began; EndDoc ends it, AbortDoc ends a failed one. EndDoc's
        // result is the spool's answer: a full disk, an unwritable Print to PDF target or an
        // offline printer fails there, after every page drew.
        let ended: Result<(), String> = unsafe {
            if r.is_ok() {
                SetLastError(0);
                if EndDoc(dc) > 0 {
                    Ok(())
                } else {
                    let e = GetLastError();
                    Err(if e == 0 { "the printer couldn't finish the job".into() } else { format!("the printer couldn't finish the job ({e})") })
                }
            } else {
                AbortDoc(dc);
                Ok(())
            }
        };
        let r = r.and(ended);
        if r.is_ok() {
            super::trace(&format!("print job spooled: {} sheets in {:.0} ms (rendering {:.0} ms, to the driver {:.0} ms, the driver's pages {:.0} ms)", sheets.page_count(), t0.elapsed().as_secs_f64() * 1000.0, spent[0], spent[1], spent[2]));
        }
        r
    });
    // The sheets' file is mapped while it's open: closed first, then removed.
    handoff.done();
    r
}

/// Where sheets are drawn: the printer's device context, our resolution, and the paper in device
/// pixels (its size, and where the printable area that the context starts at lies on it).
struct Device {
    dc: HDC,
    dpi: f32,
    paper: (i32, i32),
    offset: (i32, i32),
    grey: bool,
}

/// One sheet: rendered in bands at the device's `dpi`, each stretched over its part of the paper.
/// `spent`: rendering, handing bands to the driver, and the driver's end of page, in ms.
#[allow(unsafe_code)]
fn sheet_page(sheets: &Document, i: usize, device: &Device, spent: &mut [f64; 3]) -> Result<(), String> {
    let Device { dc, dpi, paper: phys, offset: off, grey } = *device;
    let scale = dpi / 72.0;
    let size = sheets.page_size(i).map_err(|e| reader_log::chain(&e))?;
    let (w, h) = ((size.w * scale).round().max(1.0) as u32, (size.h * scale).round().max(1.0) as u32);
    let rows = ((BAND_BYTES / (w as usize * 4)).max(1) as u32).min(h);
    // SAFETY: a printer's device context, inside StartDoc.
    if unsafe { StartPage(dc) } <= 0 {
        return Err("the printer refused a page".into());
    }
    // Scaled up from our resolution to the printer's: halftone, which smooths instead of
    // dropping rows (it needs the brush origin set after).
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, std::ptr::null_mut());
    }
    let cancel = CancelToken::new();
    let mut y = 0;
    while y < h {
        let bh = rows.min(h - y);
        let t = rune::time::now();
        let mut req = RenderRequest::page(i, scale).region(PixelRect::new(0, y, w, bh));
        req.threads = threads();
        let bmp = sheets.render_complete(&req, &cancel).map_err(super::print_error)?;
        let (bits, info) = dib(&bmp.data, bmp.width, bmp.height, grey);
        spent[0] += t.elapsed().as_secs_f64() * 1000.0;
        let t = rune::time::now();
        // The sheet covers the whole paper; the device context starts at the printable area.
        let dy0 = (y as i64 * phys.1 as i64 / h as i64) as i32;
        let dy1 = ((y + bh) as i64 * phys.1 as i64 / h as i64) as i32;
        // SAFETY: `bits` holds `bmp.height` rows as `info` describes.
        let n = unsafe {
            StretchDIBits(dc, -off.0, dy0 - off.1, phys.0, dy1 - dy0, 0, 0, bmp.width as i32, bmp.height as i32, bits.as_ptr().cast(), info.as_ptr().cast(), DIB_RGB_COLORS, SRCCOPY)
        };
        if n == 0 {
            return Err("the printer took no pixels".into());
        }
        spent[1] += t.elapsed().as_secs_f64() * 1000.0;
        y += bh;
    }
    // The driver does its work here (Microsoft Print to PDF: GDI to XPS to PDF, about 1.4 s a
    // letter page at 600 dpi on an i5-10210U, against 0.3 s of ours).
    let t = rune::time::now();
    // SAFETY: the page StartPage began.
    let ended = unsafe { EndPage(dc) };
    spent[2] += t.elapsed().as_secs_f64() * 1000.0;
    if ended <= 0 {
        return Err("the printer refused a page".into());
    }
    Ok(())
}

/// Rasteriser threads for a band: one render at a time, so all but one core (the window's).
fn threads() -> u16 {
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) as u16
}

/// RGBA pixels as a top-down device-independent bitmap: 32-bit BGRX, or 8-bit grey with a grey
/// palette (a quarter of the spool). Returns the bits (rows padded to 4 bytes) and the header.
fn dib(rgba: &[u8], w: u32, h: u32, grey: bool) -> (Vec<u8>, Vec<u8>) {
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: if grey { 8 } else { 32 },
        biCompression: BI_RGB,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: if grey { 256 } else { 0 },
        biClrImportant: 0,
    };
    let mut info = Vec::with_capacity(size_of::<BITMAPINFO>() + 256 * 4);
    // SAFETY: a plain-data header viewed as its bytes.
    #[allow(unsafe_code)]
    info.extend_from_slice(unsafe { std::slice::from_raw_parts((&header as *const BITMAPINFOHEADER).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) });
    if grey {
        for v in 0..=255u8 {
            info.extend_from_slice(&[v, v, v, 0]);
        }
    } else {
        info.extend_from_slice(&[0u8; size_of::<RGBQUAD>()]);
    }
    let (px, _) = rgba.as_chunks::<4>();
    let bits = if grey {
        let stride = (w as usize).div_ceil(4) * 4;
        let mut out = vec![255u8; stride * h as usize];
        for (y, row) in px.chunks_exact(w as usize).enumerate() {
            for (x, p) in row.iter().enumerate() {
                // Rec. 709 luma, as the grey CPU render does.
                out[y * stride + x] = ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8;
            }
        }
        out
    } else {
        px.iter().flat_map(|p| [p[2], p[1], p[0], 0]).collect()
    };
    (bits, info)
}
