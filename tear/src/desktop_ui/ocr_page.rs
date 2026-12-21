//! File ▸ Recognise text on this page (src/ocr.rs's `recognize_page`), driven as a person does:
//! offered on a page that draws an image and never on one that's only words, and a page asked for
//! is read whole, whatever text it has (a heading over a small screenshot, a scan with its own OCR
//! layer: both left alone by automatic recognition), so it never ends as "nothing to recognise",
//! and its own words stay. Recognition needs a recogniser: Vision reads the page on macOS (Done);
//! on Linux the models are placeholders (`owner` puts them in place, so nothing is fetched) that
//! don't load (Unavailable). --plant-bug: the page is queued the automatic way, not forced.
use super::{Desktop, FRAME, Pdf, settle, snap, stream};
use crate::common;
use reader_desktop::ocr::{self, State};
use serde::{Deserialize, Serialize};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ocr-page";
const BUG: &str = "recognise-page-unforced";
const NAME: &str = "ocr-page.pdf";
/// Each page's own words, and whether it draws an image (the command is offered).
const PAGES: [(&str, bool); 3] = [("A heading over a small screenshot", true), ("Invoice total 1234.56 paid in full by transfer", true), ("Only words on this page, nothing drawn", false)];

/// A heading over a picture covering an eighth of the page; a scan with an OCR layer a scanner
/// added (invisible words over it); words alone.
fn fixture() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>");
    for i in 0..3 {
        p.str(3 + i, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Resources << /Font << /F1 9 0 R >> /XObject << /Im1 10 0 R >> >> /Contents {} 0 R >>", 6 + i));
    }
    p.str(6, stream(&format!("BT /F1 12 Tf 20 360 Td ({}) Tj ET\nq 120 0 0 120 20 200 cm /Im1 Do Q", PAGES[0].0), ""));
    p.str(7, stream(&format!("q 300 0 0 400 0 0 cm /Im1 Do Q\nBT 3 Tr /F1 14 Tf 30 200 Td ({}) Tj ET", PAGES[1].0), ""));
    p.str(8, stream(&format!("BT /F1 12 Tf 20 360 Td ({}) Tj ET", PAGES[2].0), ""));
    p.str(9, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(10, format!("<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 64 >>\nstream\n{}\nendstream", "~".repeat(64)));
    p.finish()
}

pub(super) struct OcrPage;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    Recognise { page: usize },
}

impl Host for OcrPage {
    type App = Desktop;
    type Action = Action;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let path = dir.join(NAME);
        std::fs::write(&path, fixture()).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        let app = Desktop::start(dir)?;
        app.run(move |rt| {
            rt.state.open_path(path);
            settle(rt);
            // A headless frame would wait for recognition (`App::snapshot_blocks`), and Vision's
            // first run takes longer than a step may: the steps watch it instead.
            rt.state.settle = true;
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<(), Failure> {
        let Action::Recognise { page } = action;
        let planted = ctx.bug.as_deref() == Some(BUG);
        app.run(move |rt| {
            rt.state.go_to_page(page, None);
            settle(rt);
            let doc = rt.state.tab().and_then(|t| t.doc.clone()).ok_or("no document")?;
            if rt.state.tab().map(|t| t.view.vis.current) != Some(page) {
                return Err(format!("page {page} isn't the one in view"));
            }
            // Read as the app's workers read the pages in view: automatic recognition leaves
            // every page here alone.
            if !doc.ocr_regions(page).map_err(|e| e.to_string())?.is_empty() {
                return Err(format!("automatic recognition would read page {page}"));
            }
            let (words, image) = PAGES[page];
            if ocr::can_recognize_page(&rt.state) != image {
                return Err(format!("Recognise text on this page is {} on page {page}", if image { "not offered" } else { "offered" }));
            }
            if !image {
                return Ok(snap(rt));
            }
            if planted {
                // The fault: the page is queued again as automatic recognition queues it.
                rt.state.ocr.forget(doc.id());
                reader_desktop::tiles::sync(&mut rt.state);
            } else {
                ocr::recognize_page(&mut rt.state);
            }
            // Read, or with no recogniser; or still being read when the step ends (Vision prepares
            // its models on a binary's first run for longer than a step may take): never "nothing
            // to recognise", and never forgotten.
            let key = doc.id();
            let start = std::time::Instant::now();
            let state = loop {
                rt.invalidate();
                rt.frame(FRAME);
                match rt.state.ocr.state(key, page) {
                    None | Some(State::Queued | State::Running) if start.elapsed() < std::time::Duration::from_secs(6) => std::thread::sleep(std::time::Duration::from_millis(5)),
                    state => break state,
                }
            };
            if !matches!(state, Some(State::Done(_) | State::Unavailable | State::Failed | State::Queued | State::Running)) {
                return Err(format!("page {page}, asked for, ended as {state:?}"));
            }
            let text = doc.text_page(page).map_err(|e| e.to_string())?.text();
            if !text.contains(words) {
                return Err(format!("page {page} lost its own words: {text:?}"));
            }
            Ok(snap(rt))
        })
        .map(drop)
        .map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for OcrPage {
    type State = ();
    type Action = Action;
    fn info(&self) -> TestInfo {
        TestInfo { id: HOST.into(), max_steps: Some(4), bug: Some(BUG.into()), ..Default::default() }
    }
    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, OcrPage)
    }
    fn state(&self) {}
    fn choices(&self, _: &World<'_, ()>) -> Vec<Choice<Action>> {
        (0..PAGES.len()).map(|page| Choice::exact(Action::Recognise { page })).collect()
    }
    fn act(&self, w: &mut World<'_, ()>, action: Action) -> Result<(), Failure> {
        w.send(HOST, action);
        Ok(())
    }
}