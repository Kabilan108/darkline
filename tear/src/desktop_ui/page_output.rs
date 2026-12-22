//! #641: the pixels that actually leave the app, through image export and Print as image.
use super::stream;
use crate::common;
use reader_core::{CancelToken, Document, ErrorKind, RenderRequest};
use reader_export::images::{PageImageFormat, encode_rgba, render_page_image};
use reader_ops::print::{PrintOptions, print_to};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, OnceLock};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

#[path = "../../../crates/core/tests/fixtures/heavy_page.rs"]
mod heavy_page;

const HOST: &str = "desktop-ui-page-output";
const BUG: &str = "accept-partial-image";

pub(super) struct Output;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action { Export, Print, PrintStrip, ExportIncomplete, PrintIncomplete, CliIncomplete }

fn print(bytes: Vec<u8>, spool: &mut Vec<u8>) -> reader_core::Result<()> {
    let doc = reader_ops::edit::open(Arc::new(reader_ops::Bytes::Owned(bytes)), None, None)?;
    let options = PrintOptions { as_image: Some(72.), ..PrintOptions::all(1) };
    print_to(&doc, &options, spool).map(drop)
}

fn output(printing: bool) -> Result<Vec<u8>, String> {
    let bytes = common::pdf(&heavy_page::objects());
    let cancel = CancelToken::new();
    if printing {
        let mut spool = Vec::new();
        print(bytes, &mut spool).map_err(|e| e.to_string())?;
        let job = Document::from_bytes(spool, None).map_err(|e| e.to_string())?;
        return job.render_complete(&RenderRequest::page(0, 1.), &cancel).map(|b| b.data).map_err(|e| e.to_string());
    }
    let doc = Document::from_bytes(bytes, None).map_err(|e| e.to_string())?;
    let (png, _, _) = render_page_image(&doc, 0, 72., None, PageImageFormat::Png, 90, &cancel).map_err(|e| e.to_string())?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png)).read_info().map_err(|e| e.to_string())?;
    let mut pixels = vec![0; decoder.output_buffer_size().ok_or("PNG size")?];
    decoder.next_frame(&mut pixels).map_err(|e| e.to_string())?;
    Ok(pixels)
}

fn check(cli: &Path, action: Action, planted: bool) -> Result<(), String> {
    if matches!(action, Action::PrintStrip) {
        // The first 16 MiB Windows band at 600 dpi. Its two rows of shapes
        // were both blank. Keep just their centre scanlines across trials.
        static ROWS: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
        let rows = ROWS.get_or_init(|| {
            let doc = Document::from_bytes(common::pdf(&heavy_page::objects()), None).map_err(|e| e.to_string())?;
            let req = RenderRequest::page(0, 600. / 72.).threads(4).region(reader_core::PixelRect::new(0, 0, 5000, 838));
            let b = doc.render_complete(&req, &CancelToken::new()).map_err(|e| e.to_string())?;
            let mut rows = Vec::new();
            for y in [42, 70] {
                let at = (y * 600 / 72) * 5000 * 4;
                rows.extend_from_slice(&b.data[at..at + 5000 * 4]);
            }
            Ok(rows)
        }).as_ref().map_err(Clone::clone)?;
        for i in 0..80 {
            let x = 20 + i % 40 * 14;
            if !((x + 2) * 600 / 72..(x + 12) * 600 / 72).any(|x| rows[(i / 40 * 5000 + x) * 4] < 160) {
                return Err(format!("first print band missing shape {i}"));
            }
        }
        return Ok(());
    }
    if matches!(action, Action::Export | Action::Print) {
        // Two deterministic, expensive references per host, shared across seeds and replays.
        static PRINT: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
        static EXPORT: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
        let printing = matches!(action, Action::Print);
        let pixels = (if printing { &PRINT } else { &EXPORT }).get_or_init(|| output(printing)).as_ref().map_err(Clone::clone)?;
        if pixels.len() != 600 * 780 * 4 {
            return Err("wrong page size".into());
        }
        let pixel = |x: usize, y: usize| &pixels[(y * 600 + x) * 4..][..3];
        for i in 0..1000 {
            let left = 20 + i % 40 * 14;
            if !(left + 2..left + 12).any(|x| pixel(x, 714 - i / 40 * 28)[0] < 160) {
                return Err(format!("{action:?}: missing shape {i}"));
            }
        }
        if pixel(300, 745) != [0, 0, 255] {
            return Err(format!("{action:?}: missing final bar"));
        }
        return Ok(());
    }

    // All the expensive images fall inside a single tile: no subdivision can finish it.
    let bytes = common::pdf(&[
        "<</Type /Catalog /Pages 2 0 R>>".into(),
        "<</Type /Pages /Kids [3 0 R] /Count 1>>".into(),
        "<</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources <</XObject <</X 5 0 R>>>>>>".into(),
        stream(&"q 50 0 0 50 0 0 cm /X Do Q\n".repeat(125), ""),
        stream("a", "/Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode"),
    ]);
    if matches!(action, Action::CliIncomplete) {
        let mut child = Command::new(cli).args(["render", "-", "--json", "-o", "-"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        child.stdin.take().ok_or("no stdin")?.write_all(&bytes).map_err(|e| e.to_string())?;
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let failure: serde_json::Value = serde_json::from_slice(&out.stderr).map_err(|e| e.to_string())?;
        if out.status.code() != Some(6) || !out.stdout.is_empty() || failure["error"]["code"] != "render_failed" {
            return Err("render accepted a partial page or wrote pixels".into());
        }
        return Ok(());
    }
    let mut spool = Vec::new();
    let result = if matches!(action, Action::PrintIncomplete) {
        print(bytes, &mut spool)
    } else {
        let doc = Document::from_bytes(bytes, None).map_err(|e| e.to_string())?;
        let cancel = CancelToken::new();
        if planted {
            // Old exporter: encode even the prefix the renderer managed to draw.
            let b = doc.render(&RenderRequest::page(0, 1.), &cancel).map_err(|e| e.to_string())?;
            encode_rgba(b.width, b.height, &b.data, PageImageFormat::Png, 90).map(drop)
        } else {
            render_page_image(&doc, 0, 72., None, PageImageFormat::Png, 90, &cancel).map(drop)
        }
    };
    match result {
        Err(e) if e.kind == ErrorKind::IncompleteRender && spool.is_empty() => Ok(()),
        _ => Err(format!("{action:?} did not refuse partial output")),
    }
}

impl Host for Output {
    type App = PathBuf;
    type Action = Action;
    type Reply = ();
    type Snap = ();
    fn open(&self, _: &HostCtx) -> Result<PathBuf, Failure> { crate::agent_tools::cli_binary() }
    fn act(&self, cli: &mut PathBuf, action: Action, ctx: &HostCtx) -> Result<(), Failure> {
        check(cli, action, ctx.bug.as_deref() == Some(BUG)).map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for Output {
    type State = ();
    type Action = Action;
    fn info(&self) -> TestInfo {
        TestInfo { id: HOST.into(), max_steps: Some(4), bug: Some(BUG.into()), ..Default::default() }
    }
    fn hosts(&self) -> Hosts { Hosts::new().host(HOST, Output) }
    fn state(&self) {}
    fn choices(&self, _: &World<'_, ()>) -> Vec<Choice<Action>> {
        use Action::*;
        [Export, Print, PrintStrip, ExportIncomplete, PrintIncomplete, CliIncomplete].into_iter().map(Choice::exact).collect()
    }
    fn act(&self, w: &mut World<'_, ()>, action: Action) -> Result<(), Failure> {
        w.send(HOST, action);
        Ok(())
    }
}
