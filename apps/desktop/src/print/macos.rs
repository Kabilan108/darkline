//! macOS: `NSPrintOperation` run as a sheet on the window, with the system print panel (its
//! preview, printer, copies, pages, paper, layout, two-sided, presets and PDF menu) and a small
//! accessory with our two options, Comments and Markups and Print as Image.
//!
//! Nothing is written before the panel opens. Its preview
//! asks only for the pages it shows; the view makes each a print-ready page on demand (a few
//! milliseconds) and draws it with CoreGraphics where core's layout function puts it on the
//! paper, or draws our rendering of it (Print as Image). On Print, the view's `beginDocument`
//! (the job's pass, `preferredRenderingQuality` `.best`; the preview's is `.responsive`)
//! cancels AppKit's own job and hands the spooler a file, once per click, from a worker
//! (`PMPrinterPrintWithFile`):
//! - every page, the file printing right as it is (`reader_ops::print::needs_rewrite`), every
//!   page already laid out on the paper: the document's own file, as the APFS clone taken at ⌘P;
//! - otherwise our writer, those pages only (a range, the selection), with no range sent along:
//!   the hand-off ignores PrintCore's page fields, and a range covering the whole file makes
//!   macOS's filter draw every page again (minutes for 17,150 pages);
//! - all other sizes laid out by core, just as in the preview.
//!
//! macOS applies copies, pages per sheet, two-sided, odd or even, page order and paper to the
//! file; the panel's Scale it ignores there, so a scaled job is ours, laid out at that scale. Saving as PDF from the panel writes the same file there; other
//! destinations (PDF workflows, fax) let AppKit draw the view, as does any failure before the
//! hand-off. AppKit's cancelled job stays in CUPS's history as "canceled by user".

use super::{Event, Events, Failure, Handoff, Job, PrintPath};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSControlStateValueOff, NSControlStateValueOn, NSGraphicsContext, NSPrintAllPages, NSPrintCancelJob, NSPrintFirstPage, NSPrintInfo,
    NSPaperOrientation, NSPrintLastPage, NSPrintOperation, NSPrintPanelAccessorizing, NSPrintPanelAccessorySummaryItemDescriptionKey, NSPrintPanelAccessorySummaryItemNameKey,
    NSPrintPanelOptions, NSPrintRenderingQuality, NSPrintingPaginationMode, NSStackView, NSUserInterfaceLayoutOrientation, NSView, NSViewController,
    NSWindow,
};
use objc2_core_foundation::{CFData, CFRetained, CFString, CFURL, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider, CGImage, CGImageAlphaInfo, CGInterpolationQuality, CGPDFBox, CGPDFDocument, CGPDFPage,
};
use objc2_foundation::{NSArray, NSDictionary, NSEdgeInsets, NSInteger, NSNumber, NSPoint, NSRange, NSRect, NSSet, NSSize, NSString, ns_string};
use reader_ops::print::{PrintOptions, PrintPermission, Scale, Sheet, place};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use rune::time::Instant;

/// PrintCore, the print system under AppKit (ApplicationServices, part of macOS): handing a
/// file to the spooler, which AppKit has no call for.
#[allow(non_snake_case)]
mod pm {
    use std::ffi::c_void;
    pub type Obj = *mut c_void;
    pub const DESTINATION_PRINTER: u16 = 1;
    pub const DESTINATION_FILE: u16 = 2;
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        pub fn PMSessionGetCurrentPrinter(session: Obj, printer: *mut Obj) -> i32;
        pub fn PMSessionGetDestinationType(session: Obj, settings: Obj, dest: *mut u16) -> i32;
        pub fn PMSessionCopyDestinationLocation(session: Obj, settings: Obj, url: *mut *const c_void) -> i32;
        pub fn PMPrinterPrintWithFile(printer: Obj, settings: Obj, format: Obj, mime: *const c_void, url: *const c_void) -> i32;
        pub fn PMCreatePrintSettings(out: *mut Obj) -> i32;
        pub fn PMCopyPrintSettings(src: Obj, dst: Obj) -> i32;
        pub fn PMCreatePageFormat(out: *mut Obj) -> i32;
        pub fn PMCopyPageFormat(src: Obj, dst: Obj) -> i32;
        pub fn PMSetScale(format: Obj, scale: f64) -> i32;
        pub fn PMGetScale(format: Obj, scale: *mut f64) -> i32;
        pub fn PMRetain(o: Obj) -> i32;
        pub fn PMRelease(o: Obj) -> i32;
    }

    /// A PrintCore object we hold a reference to, released when dropped. PrintCore objects are
    /// reference counted like CoreFoundation's; each is used by one thread at a time.
    pub struct Held(pub Obj);
    // SAFETY: owned references, used by one thread at a time (copies made for the worker).
    unsafe impl Send for Held {}
    impl Drop for Held {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: a reference we own.
                unsafe { PMRelease(self.0) };
            }
        }
    }
}

/// The print panel as a sheet.
pub struct Panel;

impl PrintPath for Panel {
    fn print(&self, job: Job, window: Option<&rune::WindowHandle>, events: Events) {
        let (title, path) = (job.title.clone(), job.path.clone());
        if let Err(e) = run(job, window, &events) {
            events.send(Event::Failed(Failure::new(reader_i18n::t::cant_print(&title), e, &path)));
        }
    }
}

/// Print as image's resolution on paper, and in the panel's preview.
const IMAGE_DPI: f32 = reader_ops::print::IMAGE_DPI;
const PREVIEW_DPI: f32 = 144.0;
/// The print panel's options column, in points (macOS 15 and 26): our accessory takes its width.
const ACCESSORY_W: f64 = 456.0;

struct State {
    job: Job,
    pages: usize,
    markups: bool,
    as_image: bool,
    /// Print-ready pages made for the preview: page → its one-page job and that job opened.
    made: HashMap<usize, (PathBuf, CFRetained<CGPDFDocument>)>,
    /// Why the file can't print as it is, once the check is in.
    rewrite: Option<Option<&'static str>>,
    /// This run's job is handed off (one per Print click).
    handed: bool,
    events: Events,
    /// Set when the operation is over (`finish`): a save to a file waits for it.
    over: std::sync::Arc<Over>,
}

/// The operation's end, for the hand-off's worker to wait on.
#[derive(Default)]
struct Over {
    done: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}

impl Over {
    fn set(&self) {
        *self.done.lock().unwrap_or_else(|e| e.into_inner()) = true;
        self.cv.notify_all();
    }

    /// Until the operation is over, or `limit` has passed.
    fn wait(&self, limit: std::time::Duration) {
        let done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.cv.wait_timeout_while(done, limit, |d| !*d);
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.clear_made();
    }
}

impl State {
    /// How many of the document's pages this run prints: all, or the "Selection" (pages selected
    /// in the sidebar, else the current page).
    fn shown(&self, selection: bool) -> usize {
        match (selection, self.job.selected.len()) {
            (false, _) => self.pages,
            (true, 0) => 1,
            (true, n) => n,
        }
    }

    /// The page the `k`th printed page (0-based) shows.
    fn shown_at(&self, selection: bool, k: usize) -> Option<usize> {
        let p = match (selection, self.job.selected.is_empty()) {
            (false, _) => k,
            (true, true) => self.job.current,
            (true, false) => *self.job.selected.get(k)?,
        };
        (p < self.pages).then_some(p)
    }

    /// Page `idx` made print-ready (annotations by their Print flag, form values, layers, crop),
    /// on demand: what the preview draws.
    fn made(&mut self, idx: usize) -> Option<&(PathBuf, CFRetained<CGPDFDocument>)> {
        if !self.made.contains_key(&idx) {
            let out = super::job_path().map_err(|e| reader_log::error!("printing: page {} of {} for the preview: {e}", idx + 1, self.job.path.display())).ok()?;
            let o = PrintOptions { pages: vec![idx], markups: self.markups, sheet: None, as_image: None, drawn_by_us: false };
            if let Err(e) = reader_ops::print::print_document(&self.job.doc, &o, &out) {
                let _ = std::fs::remove_file(&out);
                // Cold path: this page stays blank in the preview.
                reader_log::error!("printing: page {} of {} for the preview: {}", idx + 1, self.job.path.display(), reader_log::chain(&e));
                return None;
            }
            let pdf = CFURL::from_file_path(&out).and_then(|u| CGPDFDocument::with_url(Some(&u)));
            match pdf {
                Some(pdf) => {
                    self.made.insert(idx, (out, pdf));
                }
                None => {
                    let _ = std::fs::remove_file(&out);
                    return None;
                }
            }
        }
        self.made.get(&idx)
    }

    fn clear_made(&mut self) {
        for (_, (path, _)) in self.made.drain() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Page `idx`'s size, points (core baked crop and rotation into its media box).
    fn size(&mut self, idx: usize) -> Option<(f64, f64)> {
        let (_, pdf) = self.made(idx)?;
        let p = CGPDFDocument::page(Some(pdf), 1)?;
        let r = CGPDFPage::box_rect(Some(&p), CGPDFBox::MediaBox);
        Some((r.size.width, r.size.height))
    }

    /// The check's answer (waits for it: it has had the panel's time to run).
    fn rewrite(&mut self) -> Option<&'static str> {
        if self.rewrite.is_none() {
            let r = match self.job.rewrite.take() {
                Some(h) => h.join().unwrap_or(Some("the check failed")),
                None => Some("not checked"),
            };
            self.rewrite = Some(r);
        }
        self.rewrite.flatten()
    }

    /// Page `idx` drawn by our renderer at `dpi` (on the paper), as a CoreGraphics image.
    fn image(&mut self, idx: usize, dpi: f32) -> Option<CFRetained<CGImage>> {
        let (path, _) = self.made(idx)?;
        let doc = reader_core::Document::open(path).ok()?;
        // A page too large for one render at the printer's resolution (A0 at 600 dpi) is printed
        // at the largest that fits, less sharp, not blank.
        let scale = reader_core::RenderRequest::fitting_scale(doc.page_size(0).ok()?, (dpi / 72.0).clamp(0.1, 12.0));
        let req = reader_core::RenderRequest::page(0, scale).threads(4);
        let b = match doc.render_complete(&req, &reader_core::CancelToken::new()) {
            Ok(bitmap) => bitmap,
            Err(error) => {
                if !self.handed && error.kind == reader_core::ErrorKind::IncompleteRender {
                    self.events.send(Event::Failed(Failure::new(reader_i18n::t::print_failed(), super::print_error(error), &self.job.path)));
                }
                return None;
            }
        };
        let data = CFData::from_bytes(&b.data);
        let provider = CGDataProvider::with_cf_data(Some(&data))?;
        let rgb = CGColorSpace::new_device_rgb()?;
        // SAFETY: the provider holds width * height * 4 bytes, rows of width * 4.
        unsafe {
            CGImage::new(
                b.width as usize,
                b.height as usize,
                8,
                32,
                b.width as usize * 4,
                Some(&rgb),
                CGBitmapInfo(CGImageAlphaInfo::NoneSkipLast.0),
                Some(&provider),
                std::ptr::null(),
                true,
                CGColorRenderingIntent::RenderingIntentDefault,
            )
        }
    }
}

fn current_info(mtm: MainThreadMarker) -> Option<Retained<NSPrintInfo>> {
    NSPrintOperation::currentOperation(mtm).map(|op| op.printInfo())
}

/// The paper, from the operation's print info: size, and the margins the printer can't print in.
fn sheet(info: &NSPrintInfo) -> Sheet {
    let paper = info.paperSize();
    let ib = info.imageablePageBounds();
    let mut s = Sheet::new(paper.width.max(1.0), paper.height.max(1.0));
    let (x0, y0, x1, y1) = (ib.origin.x, ib.origin.y, ib.origin.x + ib.size.width, ib.origin.y + ib.size.height);
    if ib.size.width > 1.0 && ib.size.height > 1.0 {
        s.margins = [x0.max(0.0), (paper.height - y1).max(0.0), (paper.width - x1).max(0.0), y0.max(0.0)];
    }
    s
}

/// The printable area's size: one page's rect in the view.
fn area(s: &Sheet) -> NSSize {
    let [_, _, w, h] = s.printable();
    NSSize::new(w, h)
}

/// The panel's page range over the `n` pages printed (1-based, inclusive).
fn range(info: &NSPrintInfo, n: usize) -> (usize, usize) {
    // SAFETY: AppKit's dictionary, read for documented keys holding numbers.
    let d = unsafe { info.dictionary() };
    let num = |k: &NSString| d.objectForKey(k).and_then(|o| o.downcast::<NSNumber>().ok());
    // SAFETY: AppKit's statics.
    let (all, first, last) = unsafe { (num(NSPrintAllPages), num(NSPrintFirstPage), num(NSPrintLastPage)) };
    if all.is_none_or(|a| a.boolValue()) {
        return (1, n);
    }
    let first = first.map_or(1, |v| v.integerValue().max(1) as usize).min(n);
    let last = last.map_or(n, |v| v.integerValue().max(1) as usize).clamp(first, n);
    (first, last)
}

pub struct ViewIvars {
    state: RefCell<State>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements we break; no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ReaderPrintView"]
    #[ivars = ViewIvars]
    struct PrintView;

    impl PrintView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> Bool {
            Bool::NO
        }

        /// One sheet per page printed; the view is a column of the paper's printable areas.
        /// AppKit places each page's rect at the printable area's corner whatever the margins
        /// say, so the margins are set to it too, and drawing shifts back to the paper's corner.
        #[unsafe(method(knowsPageRange:))]
        fn knows_page_range(&self, range: *mut NSRange) -> Bool {
            let mtm = self.mtm();
            let Some(info) = current_info(mtm) else { return Bool::NO };
            let n = self.ivars().state.borrow().shown(info.isSelectionOnly()).max(1);
            let s = sheet(&info);
            let [l, t, r, b] = s.margins;
            info.setLeftMargin(l);
            info.setTopMargin(t);
            info.setRightMargin(r);
            info.setBottomMargin(b);
            let area = area(&s);
            self.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(area.width, area.height * n as f64)));
            if !range.is_null() {
                // SAFETY: AppKit passes a valid out pointer.
                unsafe { *range = NSRange::new(1, n) };
            }
            Bool::YES
        }

        #[unsafe(method(rectForPage:))]
        fn rect_for_page(&self, page: NSInteger) -> NSRect {
            let mtm = self.mtm();
            let Some(info) = current_info(mtm) else { return NSRect::ZERO };
            let n = self.ivars().state.borrow().shown(info.isSelectionOnly()).max(1);
            let area = area(&sheet(&info));
            let k = (page.max(1) as usize).min(n);
            NSRect::new(NSPoint::new(0.0, area.height * (n - k) as f64), area)
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw_page();
        }

        /// Both passes start here: the preview's and, after Print, the job's.
        #[unsafe(method(beginDocument))]
        fn begin_document(&self) {
            self.hand_off();
            // SAFETY: NSView's own.
            unsafe { msg_send![super(self), beginDocument] }
        }
    }
);

impl PrintView {
    fn new(mtm: MainThreadMarker, state: State) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars { state: RefCell::new(state) });
        // SAFETY: NSView's designated initialiser.
        unsafe { msg_send![super(this), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(612.0, 792.0))] }
    }

    fn draw_page(&self) {
        let mtm = self.mtm();
        let Some(op) = NSPrintOperation::currentOperation(mtm) else { return };
        let Some(gc) = NSGraphicsContext::currentContext() else { return };
        let info = op.printInfo();
        let mut st = self.ivars().state.borrow_mut();
        let selection = info.isSelectionOnly();
        let shown = st.shown(selection);
        let k = (op.currentPage().max(1) as usize).min(shown.max(1));
        let Some(idx) = st.shown_at(selection, k - 1) else { return };
        let t0 = Instant::now();
        let Some(size) = st.size(idx) else { return };
        let sheet = st.job.layout.sheet(sheet(&info), true);
        let p = place(size, &sheet);
        let cg = gc.CGContext();
        let c = Some(&*cg);
        let a = area(&sheet);
        CGContext::save_g_state(c);
        // This page's rect in the view, then the paper's corner from the printable area's.
        CGContext::translate_ctm(c, 0.0, a.height * (shown - k) as f64);
        CGContext::clip_to_rect(c, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(a.width, a.height)));
        CGContext::translate_ctm(c, -sheet.margins[0], -sheet.margins[3]);
        let m = p.matrix();
        CGContext::concat_ctm(c, CGAffineTransform { a: m[0], b: m[1], c: m[2], d: m[3], tx: m[4], ty: m[5] });
        CGContext::clip_to_rect(c, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(size.0, size.1)));
        let image = if st.as_image && st.job.permission == PrintPermission::Allowed {
            let dpi = if gc.isDrawingToScreen() { PREVIEW_DPI } else { IMAGE_DPI };
            st.image(idx, dpi * p.scale as f32)
        } else {
            None
        };
        if let Some(img) = image {
            CGContext::set_interpolation_quality(c, CGInterpolationQuality::High);
            CGContext::draw_image(c, CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(size.0, size.1)), Some(&img));
        } else if let Some((_, pdf)) = st.made(idx) {
            // Fall back to the complete vector page for AppKit's preview and
            // workflows. The spooler's raster job fails in prepare instead.
            let page = CGPDFDocument::page(Some(pdf), 1);
            CGContext::draw_pdf_page(c, page.as_deref());
        }
        CGContext::restore_g_state(c);
        super::trace(&format!(
            "print page {} drawn ({}) in {:.1} ms on {:.2}x{:.2} pt, scale {:.4}{}",
            idx + 1,
            if op.preferredRenderingQuality() == NSPrintRenderingQuality::Best { "job" } else { "preview" },
            t0.elapsed().as_secs_f64() * 1000.0,
            sheet.width,
            sheet.height,
            p.scale,
            if p.rotated { ", turned" } else { "" }
        ));
    }

    /// On the job's pass (after Print): cancel AppKit's own job and hand the spooler a file,
    /// once. Anything that stops it before the cancel leaves AppKit to draw the job itself.
    fn hand_off(&self) {
        let mtm = self.mtm();
        let Some(op) = NSPrintOperation::currentOperation(mtm) else { return };
        let quality = op.preferredRenderingQuality();
        super::trace(&format!("print begin document (quality {})", quality.0));
        if quality != NSPrintRenderingQuality::Best {
            return;
        }
        let info = op.printInfo();
        let mut st = self.ivars().state.borrow_mut();
        if st.handed {
            return;
        }
        let t0 = Instant::now();
        let (session, settings, format) = (info.PMPrintSession().as_ptr(), info.PMPrintSettings().as_ptr(), info.PMPageFormat().as_ptr());
        let mut dest = 0u16;
        // SAFETY: the operation's PrintCore objects, alive for this call.
        unsafe { pm::PMSessionGetDestinationType(session, settings, &mut dest) };
        let to_file = match dest {
            pm::DESTINATION_PRINTER => None,
            pm::DESTINATION_FILE => match location(session, settings) {
                Some(p) => Some(p),
                None => return,
            },
            // PDF workflows, fax, preview: AppKit draws the view.
            _ => return,
        };
        // What prints: the panel's range (or Selection) of the document's pages.
        let selection = info.isSelectionOnly();
        let n = st.shown(selection);
        let (first, last) = range(&info, n);
        let pages: Vec<usize> = (first..=last).filter_map(|k| st.shown_at(selection, k - 1)).collect();
        if pages.is_empty() {
            return;
        }
        let everything = !selection && pages.len() == st.pages;
        let paper = st.job.layout.sheet(sheet(&info), true);
        // Even a smaller page may need turning or centring. Only skip the writer when
        // the original media already matches the preview, including its placement.
        let layout = pages.iter().any(|&i| st.job.sizes.get(i).is_none_or(|s| {
            let size = (s.w as f64, s.h as f64);
            size != (paper.width, paper.height) || place(size, &paper).rect != [0.0, 0.0, paper.width, paper.height]
        }));
        let image = st.as_image && st.job.permission == PrintPermission::Allowed;
        // The panel's Scale is in the page format, which the hand-off ignores: we apply it.
        let mut scale = 100.0f64;
        // SAFETY: the operation's page format, alive for this call.
        unsafe { pm::PMGetScale(format, &mut scale) };
        let scaled = (scale - 100.0).abs() > 0.01 && scale > 0.0;
        let rewrite = st.rewrite();
        let original = everything && rewrite.is_none() && !layout && !image && !scaled;
        // Copies of what the worker needs, made here on the main thread.
        let printer = match to_file {
            Some(_) => pm::Held(std::ptr::null_mut()),
            None => {
                let mut p: pm::Obj = std::ptr::null_mut();
                // SAFETY: the session's printer, retained for the worker.
                if unsafe { pm::PMSessionGetCurrentPrinter(session, &mut p) } != 0 || p.is_null() {
                    return;
                }
                unsafe { pm::PMRetain(p) };
                pm::Held(p)
            }
        };
        let (mut s2, mut f2): (pm::Obj, pm::Obj) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: fresh objects filled from the operation's own.
        let copied = unsafe { pm::PMCreatePrintSettings(&mut s2) == 0 && pm::PMCopyPrintSettings(settings, s2) == 0 && pm::PMCreatePageFormat(&mut f2) == 0 && pm::PMCopyPageFormat(format, f2) == 0 };
        let (s2, f2) = (pm::Held(s2), pm::Held(f2));
        if !copied {
            return;
        }
        if scaled {
            // Laid out at that scale by us: the spooler mustn't scale again.
            // SAFETY: our own copy of the page format.
            unsafe { pm::PMSetScale(f2.0, 100.0) };
        }
        st.handed = true;
        // SAFETY: AppKit's own value: AppKit's job is cancelled, the spooler gets ours.
        info.setJobDisposition(unsafe { NSPrintCancelJob });
        let plan = if original {
            let snapshot = st.job.snapshot.take();
            Plan::Original(snapshot.as_ref().map_or(st.job.path.clone(), |s| s.path().to_path_buf()), snapshot)
        } else {
            // Always give the writer the preview's paper. Its true page size
            // includes /UserUnit even when the displayed size matched the sheet.
            let sheet = if scaled { Sheet { scale: Scale::Percent(scale), ..paper } } else { paper };
            super::trace(&format!("print laid out on {:.2}x{:.2} pt, margins {:?}", sheet.width, sheet.height, sheet.margins));
            Plan::Write(PrintOptions { pages, markups: st.markups, sheet: Some(sheet), as_image: image.then_some(IMAGE_DPI), drawn_by_us: false })
        };
        let why = if original { "the document's own file" } else { rewrite.unwrap_or(if image { "print as image" } else if scaled { "scaled" } else if layout { "page layout" } else { "a range" }) };
        let (doc, path, title, events, over) = (st.job.doc.clone(), st.job.path.clone(), st.job.title.clone(), st.events.clone(), st.over.clone());
        drop(st);
        super::trace(&format!("print hand-off decided in {:.1} ms: {why}", t0.elapsed().as_secs_f64() * 1000.0));
        let _ = std::thread::Builder::new().name("print-handoff".into()).spawn(move || {
            reader_core::memtag::set(reader_core::memtag::Tag::Edit);
            let t = Instant::now();
            let r = submit(plan, &doc, to_file, printer, s2, f2, &over);
            match r {
                Ok((pages, bytes)) => super::trace(&format!("print handed off: {pages} pages, {bytes} bytes in {:.1} ms", t.elapsed().as_secs_f64() * 1000.0)),
                Err(e) => events.send(Event::Failed(Failure::new(reader_i18n::t::cant_print(&title), e, &path))),
            }
        });
    }
}

/// The file the spooler gets.
enum Plan {
    Original(PathBuf, Option<super::Snapshot>),
    Write(PrintOptions),
}

/// Make the file and hand it over (on a worker): to the printer, or copied where the panel's
/// Save as PDF said. Returns the pages and bytes handed over; the file goes afterwards, whatever
/// happened.
fn submit(plan: Plan, doc: &reader_ops::edit::EditDoc, to_file: Option<PathBuf>, printer: pm::Held, settings: pm::Held, format: pm::Held, over: &Over) -> Result<(usize, u64), String> {
    let (handoff, pages) = match plan {
        Plan::Original(p, snapshot) => (Handoff::Original(p, snapshot), doc.page_count()),
        Plan::Write(o) => {
            let n = o.pages.len();
            (super::prepare(doc, &o)?, n)
        }
    };
    let bytes = std::fs::metadata(handoff.path()).map(|m| m.len()).unwrap_or(0);
    let r = match &to_file {
        Some(dst) => {
            // AppKit removes its cancelled save job's file at the destination when the operation
            // ends, and ours with it if ours got there first (it usually did): copy only once the
            // operation is over. The file is made meanwhile; the minute is a bound, never waited
            // in practice (a cancelled job ends at once).
            over.wait(std::time::Duration::from_secs(60));
            std::fs::copy(handoff.path(), dst).map(|_| ()).map_err(|e| reader_log::chain(&e))
        }
        None => {
            let url = CFURL::from_file_path(handoff.path()).ok_or("the job's path")?;
            let mime = CFString::from_static_str("application/pdf");
            // SAFETY: our own copies of the session's printer, settings and page format, and a
            // file URL and MIME type that live through the call.
            let status = unsafe {
                pm::PMPrinterPrintWithFile(printer.0, settings.0, format.0, (&*mime as *const CFString).cast(), (&*url as *const CFURL).cast())
            };
            if status == 0 { Ok(()) } else { Err(format!("the print system refused the job (PrintCore error {status})")) }
        }
    };
    handoff.done();
    r.map(|_| (pages, bytes))
}

/// Where the panel's Save as PDF writes.
fn location(session: pm::Obj, settings: pm::Obj) -> Option<PathBuf> {
    let mut url: *const std::ffi::c_void = std::ptr::null();
    // SAFETY: the operation's PrintCore objects; the URL comes back retained (a Copy call).
    if unsafe { pm::PMSessionCopyDestinationLocation(session, settings, &mut url) } != 0 {
        return None;
    }
    let url = std::ptr::NonNull::new(url as *mut CFURL)?;
    // SAFETY: the +1 reference the call returned.
    let url: CFRetained<CFURL> = unsafe { CFRetained::from_raw(url) };
    url.to_file_path()
}

pub struct OptionsIvars {
    view: Retained<PrintView>,
    markups: Cell<Option<Retained<NSButton>>>,
    image: Cell<Option<Retained<NSButton>>>,
    /// Bumped on every change: the panel watches it to redraw its preview.
    generation: Cell<i64>,
}

define_class!(
    // SAFETY: NSViewController has no subclassing requirements we break; no Drop.
    #[unsafe(super(NSViewController))]
    #[thread_kind = MainThreadOnly]
    #[name = "ReaderPrintOptions"]
    #[ivars = OptionsIvars]
    struct Options;

    unsafe impl NSObjectProtocol for Options {}

    unsafe impl NSPrintPanelAccessorizing for Options {
        #[unsafe(method_id(localizedSummaryItems))]
        fn localized_summary_items(&self) -> Retained<NSArray<NSDictionary<NSString, NSString>>> {
            let st = self.ivars().view.ivars().state.borrow();
            let item = |name: &str, on: bool| {
                // SAFETY: the keys are AppKit's statics.
                let keys: [&NSString; 2] = unsafe { [NSPrintPanelAccessorySummaryItemNameKey, NSPrintPanelAccessorySummaryItemDescriptionKey] };
                let values = [NSString::from_str(name), NSString::from_str(if on { reader_i18n::t::print_on() } else { reader_i18n::t::print_off() })];
                NSDictionary::from_retained_objects(&keys, &values)
            };
            NSArray::from_retained_slice(&[item(reader_i18n::t::print_markups(), st.markups), item(reader_i18n::t::print_as_image(), st.as_image || st.job.permission == PrintPermission::LowQuality)])
        }

        #[unsafe(method_id(keyPathsForValuesAffectingPreview))]
        fn key_paths(&self) -> Retained<NSSet<NSString>> {
            NSSet::from_retained_slice(&[NSString::from_str("generation")])
        }
    }

    impl Options {
        #[unsafe(method(generation))]
        fn generation(&self) -> NSInteger {
            self.ivars().generation.get() as NSInteger
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: Option<&AnyObject>) {
            let on = |b: &Cell<Option<Retained<NSButton>>>| {
                let v = b.take();
                let s = v.as_ref().is_some_and(|b| b.state() == NSControlStateValueOn);
                b.set(v);
                s
            };
            let (markups, image) = (on(&self.ivars().markups), on(&self.ivars().image));
            let view = &self.ivars().view;
            {
                let mut st = view.ivars().state.borrow_mut();
                st.as_image = image;
                if st.markups != markups {
                    // The preview's pages are made again with the new setting.
                    st.markups = markups;
                    st.clear_made();
                }
            }
            // The panel observes `generation` (`keyPathsForValuesAffectingPreview`).
            let key = ns_string!("generation");
            // SAFETY: KVO change notifications for our own key.
            unsafe {
                let _: () = msg_send![self, willChangeValueForKey: key];
                self.ivars().generation.set(self.ivars().generation.get() + 1);
                let _: () = msg_send![self, didChangeValueForKey: key];
            }
        }
    }
);

impl Options {
    fn new(mtm: MainThreadMarker, view: &Retained<PrintView>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OptionsIvars { view: view.clone(), markups: Cell::new(None), image: Cell::new(None), generation: Cell::new(0) });
        // SAFETY: NSViewController's designated initialiser, without a nib.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithNibName: std::ptr::null::<NSString>(), bundle: std::ptr::null::<AnyObject>()] };
        let st = view.ivars().state.borrow();
        let target: &AnyObject = &this;
        // SAFETY: `toggle:` is ours and `this` outlives the buttons (the panel holds both).
        let check = |title: &str, on: bool| unsafe {
            let b = NSButton::checkboxWithTitle_target_action(&NSString::from_str(title), Some(target), Some(sel!(toggle:)), mtm);
            b.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
            b
        };
        let markups = check(reader_i18n::t::print_markups(), st.markups);
        let image = check(reader_i18n::t::print_as_image(), st.as_image);
        if st.job.permission == PrintPermission::LowQuality {
            // The document allows only low-quality printing: always images (core writes them).
            image.setState(NSControlStateValueOn);
            image.setEnabled(false);
        }
        let views: [Retained<NSView>; 2] = [Retained::into_super(Retained::into_super(markups.clone())), Retained::into_super(Retained::into_super(image.clone()))];
        let stack = NSStackView::stackViewWithViews(&NSArray::from_retained_slice(&views), mtm);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(objc2_app_kit::NSLayoutAttribute::Leading);
        stack.setSpacing(8.0);
        stack.setEdgeInsets(NSEdgeInsets { top: 12.0, left: 20.0, bottom: 12.0, right: 20.0 });
        // As wide as the panel's own options (Paper Size, Scaling), so its box lines up with theirs
        // instead of hugging the two boxes: the panel lays the accessory out by its constraints
        // (its frame alone didn't widen it).
        let fit = stack.fittingSize();
        stack.widthAnchor().constraintGreaterThanOrEqualToConstant(ACCESSORY_W).setActive(true);
        stack.setFrameSize(NSSize::new(fit.width.max(ACCESSORY_W), fit.height));
        this.setView(&stack);
        this.setTitle(Some(&NSString::from_str(crate::brand::NAME)));
        drop(st);
        this.ivars().markups.set(Some(markups));
        this.ivars().image.set(Some(image));
        this
    }
}

pub struct DelegateIvars {
    view: Retained<PrintView>,
    events: Events,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ReaderPrintDelegate"]
    #[ivars = DelegateIvars]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(printOperationDidRun:success:contextInfo:))]
        fn did_run(&self, _op: &NSPrintOperation, success: Bool, _info: *mut std::ffi::c_void) {
            super::trace(&format!("print operation done (printed: {})", success.as_bool()));
            // The delegate and accessory are let go from the app's poll (`release`), not here
            // inside the delegate's own call.
            finish(&self.ivars().view, &self.ivars().events);
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker, view: &Retained<PrintView>, events: Events) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(DelegateIvars { view: view.clone(), events });
        // SAFETY: NSObject's initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

thread_local! {
    /// The running operation's delegate and accessory (AppKit doesn't retain a delegate).
    static KEEP: RefCell<Option<(Retained<Delegate>, Retained<Options>)>> = const { RefCell::new(None) };
}

/// Let go of the finished operation's delegate and accessory (from the app's poll).
pub fn release() {
    KEEP.with(|k| k.borrow_mut().take());
}

/// The operation is over: the preview's pages and an unused snapshot go now (a job being handed
/// off owns its own file and removes it when it's spooled).
fn finish(view: &PrintView, events: &Events) {
    let mut st = view.ivars().state.borrow_mut();
    st.clear_made();
    st.job.snapshot.take();
    st.over.set();
    events.send(Event::Done);
}

/// The window's `NSWindow`, from Rune's raw handle (its `NSView`).
fn ns_window(w: &rune::WindowHandle) -> Option<Retained<NSWindow>> {
    use rune::raw_window_handle::RawWindowHandle;
    w.with_raw_handle(|h| match h.as_raw() {
        RawWindowHandle::AppKit(a) => {
            // SAFETY: Rune's live window view, used on the UI thread inside the callback.
            let view: &NSView = unsafe { a.ns_view.cast::<NSView>().as_ref() };
            view.window()
        }
        _ => None,
    })
    .ok()
    .flatten()
}

fn run(job: Job, window: Option<&rune::WindowHandle>, events: &Events) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("printing must start on the main thread")?;
    let title = job.title.clone();
    let pages = job.doc.page_count();
    // Print as Image starts off.
    // Two pages selected or more (`print::source`): the panel starts on Selection.
    let selection = !job.selected.is_empty();
    let landscape = job.layout.landscape;
    let state = State { job, pages, markups: true, as_image: false, made: HashMap::new(), rewrite: None, handed: false, events: events.clone(), over: Default::default() };
    let view = PrintView::new(mtm, state);
    // A copy of the app's print info: the panel's last choices (printer, paper) carry over.
    // SAFETY: NSPrintInfo implements NSCopying.
    let info: Retained<NSPrintInfo> = unsafe { msg_send![&*NSPrintInfo::sharedPrintInfo(), copy] };
    info.setOrientation(if landscape { NSPaperOrientation::Landscape } else { NSPaperOrientation::Portrait });
    // Our view lays each page out on the paper itself: no margins, no pagination of AppKit's.
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    info.setHorizontallyCentered(false);
    info.setVerticallyCentered(false);
    info.setHorizontalPagination(NSPrintingPaginationMode::Clip);
    info.setVerticalPagination(NSPrintingPaginationMode::Clip);
    info.setSelectionOnly(selection);
    let op = NSPrintOperation::printOperationWithView_printInfo(&view, &info);
    op.setJobTitle(Some(&NSString::from_str(&title)));
    let panel = op.printPanel();
    panel.setOptions(
        panel.options()
            | NSPrintPanelOptions::ShowsCopies
            | NSPrintPanelOptions::ShowsPageRange
            | NSPrintPanelOptions::ShowsPaperSize
            | NSPrintPanelOptions::ShowsOrientation
            | NSPrintPanelOptions::ShowsScaling
            | NSPrintPanelOptions::ShowsPrintSelection
            | NSPrintPanelOptions::ShowsPreview,
    );
    let options = Options::new(mtm, &view);
    // SAFETY: `Options` implements NSPrintPanelAccessorizing.
    unsafe { panel.addAccessoryController(&options) };
    let delegate = Delegate::new(mtm, &view, events.clone());
    let win = window.and_then(ns_window);
    match win {
        Some(w) => {
            KEEP.with(|k| *k.borrow_mut() = Some((delegate.clone(), options)));
            // SAFETY: the selector matches the delegate method's signature.
            unsafe { op.runOperationModalForWindow_delegate_didRunSelector_contextInfo(&w, Some(&delegate), Some(sel!(printOperationDidRun:success:contextInfo:)), std::ptr::null_mut()) };
            super::trace(&format!("print sheet attached: {}", w.attachedSheet().is_some()));
        }
        None => {
            // No window to hang a sheet on: a modal run.
            op.setShowsProgressPanel(false);
            let ok = op.runOperation();
            super::trace(&format!("print operation done (printed: {ok})"));
            finish(&view, events);
        }
    }
    Ok(())
}
