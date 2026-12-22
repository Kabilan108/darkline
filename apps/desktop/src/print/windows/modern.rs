//! The Windows 11 print dialog (`IPrintManagerInterop`), with its preview drawn by us.
//!
//! The dialog runs in PrintDialog.exe and asks the print document source we hand it for pages:
//! `Paginate` when its settings change (we say how many sheets), `MakePage` for each sheet it
//! previews (our renderer's pixels, as a texture) and `MakeDocument` on Print, where the job's
//! sheets go into the job as XPS pages of PNG bands. Preview and job
//! are the same print-ready PDF's pages (`reader_ops::print`, laid out on the dialog's paper by
//! core's `place`), so what the preview shows is what prints. The driver applies copies, two-sided,
//! the paper's tray and colour from the PrintTicket; we apply the pages, the layout and Comments
//! and Markups, our one option among the dialog's settings.

use super::super::{Job, prepare, trace};
use super::{BAND_BYTES, MAX_DPI, threads};
use reader_core::{CancelToken, Document, PixelRect, RenderRequest};
use reader_i18n::t;
use reader_ops::print::{LOW_QUALITY_DPI, PrintOptions, PrintPermission, Sheet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::Foundation::{IPropertyValue, PropertyValue, TypedEventHandler};
use windows::Graphics::Printing::OptionDetails::{PrintTaskOptionChangedEventArgs, PrintTaskOptionDetails};
use windows::Graphics::Printing::{
    IPrintDocumentSource, IPrintDocumentSource_Impl, PrintColorMode, PrintManager, PrintOrientation, PrintTaskCompletedEventArgs, PrintTaskCompletion, PrintTaskOptions,
    PrintTaskRequestedEventArgs, PrintTaskSourceRequestedHandler, StandardPrintTaskOptions,
};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat8bppGray, GUID_WICPixelFormat24bppBGR, IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::Graphics::Printing::{FinalPageCount, IPrintPreviewDxgiPackageTarget};
use windows::Win32::Storage::Xps::Printing::{ID_DOCUMENTPACKAGETARGET_MSXPS, IPrintDocumentPackageTarget};
use windows::Win32::Storage::Xps::{IXpsDocumentPackageTarget, XPS_IMAGE_TYPE_PNG, XPS_POINT, XPS_RECT, XPS_SEGMENT_TYPE_LINE, XPS_SIZE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_SET};
use windows::Win32::System::WinRT::Printing::{
    IPrintDocumentPageSource, IPrintDocumentPageSource_Impl, IPrintManagerInterop, IPrintPreviewPageCollection, IPrintPreviewPageCollection_Impl,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage};
use windows::core::{HSTRING, IInspectable, Interface, Ref, implement};
use windows_future::{AsyncStatus, IAsyncOperation};

/// Our option's id among the dialog's.
const MARKUPS: &str = "markups";
/// `MakePage`'s "the page the app shows first": the dialog's preview opens on it, and its
/// "Current page" prints it.
const JOB_PAGE_APPLICATION_DEFINED: u32 = u32::MAX;

/// How the dialog went.
pub enum Shown {
    /// It showed: printed, cancelled, or the job failed.
    Done(Result<(), String>),
    /// This Windows has no such dialog for the window (why): the classic one is next.
    Unavailable(Box<Job>, String),
}

/// What the dialog's settings print.
struct Plan {
    /// The document's pages (0-based), one a sheet.
    pages: Vec<usize>,
    sheet: Sheet,
    dpi: f32,
    grey: bool,
    markups: bool,
}

/// Shared by the dialog's callbacks, which come from the print system's threads.
struct Shared {
    state: Mutex<State>,
    owner: isize,
    /// The dialog asked for a print task.
    requested: AtomicBool,
    completion: Mutex<Option<PrintTaskCompletion>>,
}

struct State {
    /// Taken back when the dialog can't show.
    job: Option<Job>,
    markups: bool,
    suggested: bool,
    /// The last `Paginate`'s settings, which `MakePage` draws.
    plan: Option<Plan>,
    preview: Option<IPrintPreviewDxgiPackageTarget>,
    /// The preview's textures' device.
    device: Option<ID3D11Device>,
    failed: Option<String>,
}

// SAFETY: the COM objects here are the print system's preview target, which it calls from its
// own threads, and a Direct3D 11 device, which is thread-safe; all are used under the lock.
#[allow(unsafe_code)]
unsafe impl Send for State {}

impl State {
    fn job(&self) -> windows::core::Result<&Job> {
        self.job.as_ref().ok_or_else(|| E_FAIL.into())
    }
}

fn fail(e: impl std::fmt::Display) -> windows::core::Error {
    windows::core::Error::new(E_FAIL, e.to_string())
}

fn string(v: &IInspectable) -> windows::core::Result<String> {
    Ok(v.cast::<IPropertyValue>()?.GetString()?.to_string())
}

/// The dialog over `owner`, and the job it asks for.
#[allow(unsafe_code)]
pub fn show(job: Job, owner: isize) -> Shown {
    if owner == 0 {
        return Shown::Unavailable(Box::new(job), "no window".into());
    }
    let hwnd = HWND(owner as *mut _);
    let interop = match windows::core::factory::<PrintManager, IPrintManagerInterop>() {
        Ok(i) => i,
        Err(e) => return Shown::Unavailable(Box::new(job), e.message()),
    };
    // SAFETY: the app's window, alive while it owns the dialog.
    let manager: PrintManager = match unsafe { interop.GetForWindow(hwnd) } {
        Ok(m) => m,
        Err(e) => return Shown::Unavailable(Box::new(job), format!("GetForWindow: {}", e.message())),
    };
    let shared = Arc::new(Shared {
        state: Mutex::new(State { job: Some(job), markups: true, suggested: false, plan: None, preview: None, device: None, failed: None }),
        owner,
        requested: AtomicBool::new(false),
        completion: Mutex::new(None),
    });
    let s = shared.clone();
    let handler = TypedEventHandler::<PrintManager, PrintTaskRequestedEventArgs>::new(move |_, args| requested(&s, args.ok()?));
    let token = match manager.PrintTaskRequested(&handler) {
        Ok(t) => t,
        Err(e) => return Shown::Unavailable(Box::new(shared.state.lock().unwrap().job.take().unwrap()), e.message()),
    };
    let t0 = rune::time::now();
    // SAFETY: as GetForWindow.
    let op = unsafe { interop.ShowPrintUIForWindowAsync::<IAsyncOperation<bool>>(hwnd) };
    let shown = op.map_err(|e| e.message()).and_then(|op| {
        pump(|| !matches!(op.Status(), Ok(AsyncStatus::Started)));
        match op.Status() {
            Ok(AsyncStatus::Completed) if op.GetResults().unwrap_or(false) => Ok(()),
            s => Err(format!("ShowPrintUIForWindowAsync: {s:?}, {}", op.ErrorCode().map_or(String::new(), |e| e.message()))),
        }
    });
    if let Err(why) = shown {
        let _ = manager.RemovePrintTaskRequested(token);
        if !shared.requested.load(Ordering::SeqCst) {
            return Shown::Unavailable(Box::new(shared.state.lock().unwrap().job.take().unwrap()), why);
        }
        return Shown::Done(Err(why));
    }
    trace(&format!("print dialog shown in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0));
    // The dialog is modeless and the job spools after it closes: until the task says it's done.
    pump(|| shared.completion.lock().unwrap().is_some());
    let _ = manager.RemovePrintTaskRequested(token);
    let completion = shared.completion.lock().unwrap().take();
    let mut st = shared.state.lock().unwrap();
    // The dialog's references to us outlive it a little: let go of the document now.
    st.job = None;
    st.preview = None;
    trace(&format!("print task {completion:?}"));
    Shown::Done(match (st.failed.take(), completion) {
        (Some(e), _) => Err(e),
        (None, Some(PrintTaskCompletion::Failed)) => Err("the print system failed the job".into()),
        _ => Ok(()),
    })
}

/// This thread's messages (the dialog's calls to us arrive as messages) until `done`; completion
/// events come from pool threads without one, so it looks every 50 ms too.
#[allow(unsafe_code)]
fn pump(done: impl Fn() -> bool) {
    let mut msg = MSG::default();
    while !done() {
        // SAFETY: waits on no handles, only for this thread's messages; then dispatches them.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

/// The dialog wants a print task: its pages are ours, its options the standard ones and ours.
fn requested(shared: &Arc<Shared>, args: &PrintTaskRequestedEventArgs) -> windows::core::Result<()> {
    shared.requested.store(true, Ordering::SeqCst);
    // This panel opens on All, unlike the classic dialog's Selection. Wait
    // until the task is requested (no classic fallback) to change its seed.
    let (title, landscape) = {
        let mut st = shared.state.lock().unwrap();
        let job = st.job.as_mut().ok_or(E_FAIL)?;
        if !job.selected.is_empty() {
            job.layout = job.layout.mode.layout(&job.sizes, &[]);
        }
        (job.title.clone(), job.layout.landscape)
    };
    let s = shared.clone();
    let source = PrintTaskSourceRequestedHandler::new(move |a| {
        let source: IPrintDocumentSource = Source(s.clone()).into();
        a.ok()?.SetSource(&source)
    });
    let task = args.Request()?.CreatePrintTask(&HSTRING::from(title), &source)?;
    let options = task.Options()?;
    let suggested = options.SetOrientation(if landscape { PrintOrientation::Landscape } else { PrintOrientation::Portrait }).is_ok();
    shared.state.lock().unwrap().suggested = suggested;
    let ranges = options.PageRangeOptions()?;
    ranges.SetAllowAllPages(true)?;
    ranges.SetAllowCurrentPage(true)?;
    ranges.SetAllowCustomSetOfPages(true)?;
    let details = PrintTaskOptionDetails::GetFromPrintTaskOptions(&options)?;
    let shown = details.DisplayedOptions()?;
    shown.Clear()?;
    for o in [
        StandardPrintTaskOptions::Copies()?,
        StandardPrintTaskOptions::CustomPageRanges()?,
        StandardPrintTaskOptions::Orientation()?,
        StandardPrintTaskOptions::MediaSize()?,
        StandardPrintTaskOptions::ColorMode()?,
        StandardPrintTaskOptions::Duplex()?,
    ] {
        shown.Append(&o)?;
    }
    let markups = details.CreateItemListOption(&HSTRING::from(MARKUPS), &HSTRING::from(t::print_markups()))?;
    markups.AddItem(&HSTRING::from("on"), &HSTRING::from(t::print_on()))?;
    markups.AddItem(&HSTRING::from("off"), &HSTRING::from(t::print_off()))?;
    markups.TrySetValue(&PropertyValue::CreateString(&HSTRING::from("on"))?)?;
    shown.Append(&HSTRING::from(MARKUPS))?;
    let s = shared.clone();
    details.OptionChanged(&TypedEventHandler::<PrintTaskOptionDetails, PrintTaskOptionChangedEventArgs>::new(move |d, e| {
        if string(&e.ok()?.OptionId()?)? != MARKUPS {
            return Ok(());
        }
        let on = string(&d.ok()?.Options()?.Lookup(&HSTRING::from(MARKUPS))?.Value()?)? == "on";
        let preview = {
            let mut st = s.state.lock().unwrap();
            st.markups = on;
            st.preview.clone()
        };
        // SAFETY: the dialog's preview target: it paginates again.
        #[allow(unsafe_code)]
        preview.map_or(Ok(()), |p| unsafe { p.InvalidatePreview() })
    }))?;
    let s = shared.clone();
    task.Completed(&TypedEventHandler::<_, PrintTaskCompletedEventArgs>::new(move |_, e| {
        *s.completion.lock().unwrap() = Some(e.ok()?.Completion()?);
        Ok(())
    }))?;
    Ok(())
}

/// The dialog's settings for `job`: its pages (the Pages choice: none listed is all), the paper
/// and printable area of its first sheet, the printer's resolution and colour.
fn plan(job: &Job, options: &PrintTaskOptions, markups: bool, suggested: bool) -> windows::core::Result<Plan> {
    let d = options.GetPageDescription(1)?;
    let pt = |dip: f32| dip as f64 * 72.0 / 96.0;
    let (w, h, r) = (d.PageSize.Width, d.PageSize.Height, d.ImageableRect);
    // The selected printer can change after SetOrientation. Flipped modes
    // are explicit panel choices even when the dimensions did not swap.
    let orientation = options.Orientation().ok();
    let can_choose = match orientation {
        Some(PrintOrientation::NotAvailable) => false,
        Some(PrintOrientation::Portrait | PrintOrientation::Landscape) => true,
        _ => suggested,
    };
    let mut sheet = job.layout.sheet(Sheet::new(pt(w), pt(h)), can_choose);
    if matches!(orientation, Some(PrintOrientation::PortraitFlipped | PrintOrientation::LandscapeFlipped)) {
        sheet.auto_rotate = false;
    }
    sheet.margins = [pt(r.X), pt(r.Y), pt(w - r.X - r.Width), pt(h - r.Y - r.Height)].map(|m| m.max(0.0));
    let n = job.doc.page_count();
    let ranges = options.CustomPageRanges()?;
    let mut pages = Vec::new();
    for i in 0..ranges.Size()? {
        let r = ranges.GetAt(i)?;
        let (a, b) = (r.FirstPageNumber()?.max(1) as usize, (r.LastPageNumber()?.max(0) as usize).min(n));
        pages.extend((a - 1)..b);
    }
    if pages.is_empty() {
        pages = (0..n).collect();
    }
    let low = job.permission == PrintPermission::LowQuality;
    let dpi = (d.DpiX.max(d.DpiY).max(72) as f32).min(if low { LOW_QUALITY_DPI } else { MAX_DPI });
    let grey = matches!(options.ColorMode()?, PrintColorMode::Grayscale | PrintColorMode::Monochrome);
    Ok(Plan { pages, sheet, dpi, grey, markups })
}

/// The document source the dialog prints from.
#[implement(IPrintDocumentSource, IPrintDocumentPageSource)]
struct Source(Arc<Shared>);

impl IPrintDocumentSource_Impl for Source_Impl {}

#[allow(unsafe_code)]
impl IPrintDocumentPageSource_Impl for Source_Impl {
    fn GetPreviewPageCollection(&self, target: Ref<IPrintDocumentPackageTarget>) -> windows::core::Result<IPrintPreviewPageCollection> {
        // SAFETY: the dialog's package target, asked for its preview's.
        let preview: IPrintPreviewDxgiPackageTarget = unsafe { target.ok()?.GetPackageTarget(&IPrintPreviewDxgiPackageTarget::IID) }?;
        self.0.state.lock().unwrap().preview = Some(preview);
        Ok(Collection(self.0.clone()).into())
    }

    fn MakeDocument(&self, options: Ref<IInspectable>, target: Ref<IPrintDocumentPackageTarget>) -> windows::core::Result<()> {
        let options: PrintTaskOptions = options.ok()?.cast()?;
        let mut st = self.0.state.lock().unwrap();
        let plan = plan(st.job()?, &options, st.markups, st.suggested)?;
        let r = print(st.job()?, &plan, target.ok()?);
        if let Err(e) = &r {
            st.failed = Some(e.clone());
        }
        r.map_err(fail)
    }
}

/// The preview's pages.
#[implement(IPrintPreviewPageCollection)]
struct Collection(Arc<Shared>);

#[allow(unsafe_code)]
impl IPrintPreviewPageCollection_Impl for Collection_Impl {
    fn Paginate(&self, _current: u32, options: Ref<IInspectable>) -> windows::core::Result<()> {
        let options: PrintTaskOptions = options.ok()?.cast()?;
        let mut st = self.0.state.lock().unwrap();
        let plan = plan(st.job()?, &options, st.markups, st.suggested)?;
        let preview = st.preview.clone().ok_or_else(|| fail("no preview target"))?;
        trace(&format!(
            "print preview: {} sheets of {:.0}x{:.0} pt, margins {:?}, {} dpi{}{}",
            plan.pages.len(),
            plan.sheet.width,
            plan.sheet.height,
            plan.sheet.margins.map(|m| m.round()),
            plan.dpi,
            if plan.grey { ", grey" } else { "" },
            if plan.markups { "" } else { ", no markups" }
        ));
        let n = plan.pages.len() as u32;
        st.plan = Some(plan);
        // SAFETY: the dialog's preview target.
        unsafe { preview.SetJobPageCount(FinalPageCount, n) }
    }

    fn MakePage(&self, page: u32, width: f32, height: f32) -> windows::core::Result<()> {
        let t0 = rune::time::now();
        let mut st = self.0.state.lock().unwrap();
        let (plan, job) = (st.plan.as_ref().ok_or_else(|| fail("not paginated"))?, st.job()?);
        // The sheet of the page the view is on (else the first, as the pages chosen may leave it out).
        let page = if page == JOB_PAGE_APPLICATION_DEFINED { plan.pages.iter().position(|&p| p == job.current).map_or(1, |i| i as u32 + 1) } else { page };
        let Some(&index) = plan.pages.get(page as usize - 1) else { return Ok(()) };
        // The sheet fills the preview's box (in DIPs), in the window's pixels.
        // SAFETY: the app's window.
        let px = unsafe { GetDpiForWindow(HWND(self.0.owner as *mut _)) }.max(96) as f64 / 96.0;
        let fit = (width as f64 / (plan.sheet.width * 96.0 / 72.0)).min(height as f64 / (plan.sheet.height * 96.0 / 72.0));
        let scale = (fit * px * 96.0 / 72.0) as f32;
        let o = PrintOptions { pages: vec![index], markups: plan.markups, sheet: Some(plan.sheet), as_image: None, drawn_by_us: true };
        let grey = plan.grey;
        let handoff = prepare(&job.doc, &o).map_err(fail)?;
        let bmp = Document::open(handoff.path()).map_err(|e| fail(reader_log::chain(&e))).and_then(|sheets| {
            let mut req = RenderRequest::page(0, scale);
            req.threads = threads();
            sheets.render_complete(&req, &CancelToken::new()).map_err(|e| fail(super::super::print_error(e)))
        });
        handoff.done();
        let bmp = bmp?;
        let pixels = bgra(&bmp.data, grey);
        if st.device.is_none() {
            st.device = Some(device().map_err(fail)?);
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: bmp.width,
            Height: bmp.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let data = D3D11_SUBRESOURCE_DATA { pSysMem: pixels.as_ptr().cast(), SysMemPitch: bmp.width * 4, SysMemSlicePitch: 0 };
        let mut texture = None;
        // SAFETY: `pixels` holds the texture's rows as `desc` and `data` describe.
        unsafe { st.device.as_ref().unwrap().CreateTexture2D(&desc, Some(&data), Some(&mut texture)) }?;
        let surface: IDXGISurface = texture.ok_or_else(|| fail("no texture"))?.cast()?;
        let dpi = scale * 72.0;
        let preview = st.preview.clone().ok_or_else(|| fail("no preview target"))?;
        // SAFETY: the dialog's preview target, given the page's pixels.
        unsafe { preview.DrawPage(page, &surface, dpi, dpi) }?;
        trace(&format!("print preview page {page}: {}x{} px in {:.0} ms (box {width:.0}x{height:.0})", bmp.width, bmp.height, t0.elapsed().as_secs_f64() * 1000.0));
        Ok(())
    }
}

/// A Direct3D 11 device: the GPU's, else WARP's.
#[allow(unsafe_code)]
fn device() -> windows::core::Result<ID3D11Device> {
    let make = |kind: D3D_DRIVER_TYPE| {
        let mut device = None;
        // SAFETY: a device of its own, with Direct2D's BGRA.
        unsafe { D3D11CreateDevice(None, kind, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None) }
            .and_then(|()| device.ok_or_else(|| E_FAIL.into()))
    };
    make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))
}

/// RGBA as BGRA, or as grey (Rec. 709 luma, as `dib`).
fn bgra(rgba: &[u8], grey: bool) -> Vec<u8> {
    let (px, _) = rgba.as_chunks::<4>();
    if grey {
        px.iter().flat_map(|p| {
            let v = ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8;
            [v, v, v, 255]
        }).collect()
    } else {
        px.iter().flat_map(|p| [p[2], p[1], p[0], 255]).collect()
    }
}

/// The job's sheets into `target` as XPS: each sheet rendered in bands at `plan.dpi`, each band
/// a PNG (24-bit, or 8-bit grey) filling its strip of the page. The job holds only compressed
/// pages: Direct2D's print control hands the spooler raw bitmaps, some 135 MB a letter page at
/// 600 dpi with three in flight (535 MB at the peak against GDI's 353 for the same 15 pages).
#[allow(unsafe_code)]
fn print(job: &Job, plan: &Plan, target: &IPrintDocumentPackageTarget) -> Result<(), String> {
    let options = PrintOptions { pages: plan.pages.clone(), markups: plan.markups, sheet: Some(plan.sheet), as_image: None, drawn_by_us: true };
    trace(&format!(
        "print job: {} pages on {:.0}x{:.0} pt at {} dpi, margins {:?}{}",
        options.pages.len(),
        plan.sheet.width,
        plan.sheet.height,
        plan.dpi,
        plan.sheet.margins.map(|m| m.round()),
        if plan.grey { ", grey" } else { "" }
    ));
    let handoff = prepare(&job.doc, &options)?;
    let sheets = Document::open(handoff.path()).map_err(|e| reader_log::chain(&e));
    let e = |e: windows::core::Error| e.message();
    let r = sheets.and_then(|sheets| {
        let t0 = rune::time::now();
        let mut spent = [0.0f64; 3];
        let scale = plan.dpi / 72.0;
        let dip = 96.0 / plan.dpi;
        let cancel = CancelToken::new();
        // SAFETY: the job's XPS writer and WIC's PNG encoder, given buffers that outlive each call.
        unsafe {
            let xps: IXpsDocumentPackageTarget = target.GetPackageTarget(&ID_DOCUMENTPACKAGETARGET_MSXPS).map_err(e)?;
            let f = xps.GetXpsOMFactory().map_err(e)?;
            let part = |name: &str| f.CreatePartUri(&HSTRING::from(name)).map_err(e);
            let writer = xps.GetXpsOMPackageWriter(&part("/FixedDocumentSequence.fdseq")?, None).map_err(e)?;
            writer.StartNewDocument(&part("/Documents/1/FixedDocument.fdoc")?, None, None, None, None).map_err(e)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(e)?;
            for i in 0..sheets.page_count() {
                let size = sheets.page_size(i).map_err(|e| reader_log::chain(&e))?;
                let (w, h) = ((size.w * scale).round().max(1.0) as u32, (size.h * scale).round().max(1.0) as u32);
                let rows = ((BAND_BYTES / (w as usize * 4)).max(1) as u32).min(h);
                let paper = XPS_SIZE { width: size.w * 96.0 / 72.0, height: size.h * 96.0 / 72.0 };
                let page = f.CreatePage(&paper, &HSTRING::from("und"), &part(&format!("/Documents/1/Pages/{}.fpage", i + 1))?).map_err(e)?;
                let visuals = page.GetVisuals().map_err(e)?;
                let (mut y, mut band) = (0, 0);
                while y < h {
                    let bh = rows.min(h - y);
                    let t = rune::time::now();
                    let mut req = RenderRequest::page(i, scale).region(PixelRect::new(0, y, w, bh));
                    req.threads = threads();
                    let bmp = sheets.render_complete(&req, &cancel).map_err(super::super::print_error)?;
                    spent[0] += t.elapsed().as_secs_f64() * 1000.0;
                    let t = rune::time::now();
                    let png = png(&wic, &bmp.data, bmp.width, bmp.height, plan.grey).map_err(e)?;
                    spent[1] += t.elapsed().as_secs_f64() * 1000.0;
                    band += 1;
                    let image = f.CreateImageResource(&png, XPS_IMAGE_TYPE_PNG, &part(&format!("/Documents/1/Resources/Images/{}-{band}.png", i + 1))?).map_err(e)?;
                    // The PNG has no resolution: 96 dpi, so its box is its pixels.
                    let viewbox = XPS_RECT { x: 0.0, y: 0.0, width: bmp.width as f32, height: bmp.height as f32 };
                    let (top, bottom, right) = (y as f32 * dip, (y + bh) as f32 * dip, w as f32 * dip);
                    let viewport = XPS_RECT { x: 0.0, y: top, width: right, height: bottom - top };
                    let brush = f.CreateImageBrush(&image, &viewbox, &viewport).map_err(e)?;
                    let figure = f.CreateGeometryFigure(&XPS_POINT { x: 0.0, y: top }).map_err(e)?;
                    let corners = [right, top, right, bottom, 0.0, bottom];
                    figure.SetSegments(3, 6, [XPS_SEGMENT_TYPE_LINE; 3].as_ptr(), corners.as_ptr(), [true.into(); 3].as_ptr()).map_err(e)?;
                    figure.SetIsClosed(true).map_err(e)?;
                    figure.SetIsFilled(true).map_err(e)?;
                    let geometry = f.CreateGeometry().map_err(e)?;
                    geometry.GetFigures().map_err(e)?.Append(&figure).map_err(e)?;
                    let path = f.CreatePath().map_err(e)?;
                    path.SetGeometryLocal(&geometry).map_err(e)?;
                    path.SetFillBrushLocal(&brush).map_err(e)?;
                    visuals.Append(&path).map_err(e)?;
                    y += bh;
                }
                let t = rune::time::now();
                writer.AddPage(&page, &paper, None, None, None, None).map_err(e)?;
                spent[2] += t.elapsed().as_secs_f64() * 1000.0;
            }
            writer.Close().map_err(e)?;
        }
        trace(&format!(
            "print job spooled: {} sheets in {:.0} ms (rendering {:.0} ms, PNG {:.0} ms, to the job {:.0} ms)",
            sheets.page_count(),
            t0.elapsed().as_secs_f64() * 1000.0,
            spent[0],
            spent[1],
            spent[2]
        ));
        Ok(())
    });
    // The sheets' file is mapped while it's open: closed first, then removed.
    handoff.done();
    r
}

/// RGBA pixels as a PNG in memory: 24-bit BGR, or 8-bit grey (Rec. 709 luma, as `dib`).
#[allow(unsafe_code)]
fn png(wic: &IWICImagingFactory, rgba: &[u8], w: u32, h: u32, grey: bool) -> windows::core::Result<IStream> {
    let (px, _) = rgba.as_chunks::<4>();
    let (bits, mut format, stride) = if grey {
        (px.iter().map(|p| ((p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) >> 8) as u8).collect::<Vec<_>>(), GUID_WICPixelFormat8bppGray, w)
    } else {
        (px.iter().flat_map(|p| [p[2], p[1], p[0]]).collect(), GUID_WICPixelFormat24bppBGR, w * 3)
    };
    let wanted = format;
    // SAFETY: a memory stream of our own, encoded into from `bits`.
    unsafe {
        let stream = SHCreateMemStream(None).ok_or_else(|| fail("no memory for a PNG"))?;
        let encoder = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| fail("no PNG frame"))?;
        frame.Initialize(None)?;
        frame.SetSize(w, h)?;
        frame.SetPixelFormat(&mut format)?;
        if format != wanted {
            return Err(fail("WIC's PNG encoder changed the pixel format"));
        }
        frame.WritePixels(h, stride, &bits)?;
        frame.Commit()?;
        encoder.Commit()?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        Ok(stream)
    }
}
