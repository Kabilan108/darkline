//! Real Settings, Print shortcut and job controls, then the same layout the native
//! dialogs use with the returned paper. Plant the old always-rotate behaviour.
use super::{Desktop, Pdf, Rt, key, mod_key, settle, snap, stream};
use crate::common;
use reader_desktop::print::Orientation::{self, Auto, Landscape, Portrait};
use reader_desktop::rune::{Key, Mods};
use reader_ops::print::{PrintOptions, Sheet, place, print_to};
use serde::{Deserialize, Serialize};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-print-orientation";
const BUG: &str = "print-rotate-despite-override";

pub(super) struct Printing;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action { Automatic, FixedPortrait, FixedLandscape, ChangeInPanel, FixedTray, ToggleDefault }

fn click(rt: &mut Rt, id: &str) -> Result<(), String> {
    let (x, y) = rt.find(id).ok_or_else(|| format!("{id} not shown"))?;
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
    Ok(())
}

fn check(rt: &mut Rt, action: Action, planted: bool) -> Result<(), String> {
    use Action::*;
    let default = Orientation::configured();
    if matches!(action, ToggleDefault) {
        mod_key(rt, ',');
        settle(rt);
        click(rt, "print-auto-orientation-switch")?;
        key(rt, Key::Escape, Mods::default());
        if Orientation::configured() != if default == Auto { Portrait } else { Auto } {
            return Err("the Settings switch didn't change the next job's default".into());
        }
        return Ok(());
    }
    mod_key(rt, 'p');
    settle(rt);
    let choice = |rt: &Rt| rt.state.print.choice.map(|(_, m)| m);
    if choice(rt) != Some(default) {
        return Err(format!("Print opened on {:?}, expected {default:?}", choice(rt)));
    }
    if !rt.elements().iter().any(|e| e.key.as_deref() == Some("print-continue") && e.focused) {
        return Err("Return cannot advance directly to the print panel".into());
    }
    let (id, expected) = match action {
        FixedPortrait => ("print-portrait", Portrait),
        FixedLandscape => ("print-landscape", Landscape),
        _ => ("print-auto", Auto),
    };
    click(rt, id)?;
    let mode = choice(rt).ok_or("Print closed when picking orientation")?;
    if mode != expected {
        return Err(format!("picked {expected:?}, got {mode:?}"));
    }
    let tab = rt.state.tab().ok_or("no document")?;
    let sizes = &tab.view.layout.sizes;
    // The fixture has tall, wide and square pages. A wide-only selection on a
    // portrait-only printer must still use the whole printable area.
    let expected_sizes = [(400., 500.), (500., 400.), (400., 500.), (500., 400.), (400., 400.)];
    if !sizes.iter().map(|s| (s.w, s.h)).eq(expected_sizes) {
        return Err(format!("wrong displayed crops: {sizes:?}"));
    }
    let fixed = matches!(action, FixedTray);
    let selected = mode.layout(sizes, &[1, 3]);
    // A panel without a Selection option opens on All instead.
    let layout = if fixed { selected } else { selected.mode.layout(sizes, &[]) };
    if layout.landscape != (fixed || mode == Landscape) {
        return Err(format!("{action:?}: wrong initial paper"));
    }
    let wide = matches!(action, ChangeInPanel | FixedLandscape);
    let mut sheet = layout.sheet(if wide { Sheet::new(500., 400.) } else { Sheet::new(400., 500.) }, !fixed);
    if planted {
        sheet.auto_rotate = true;
    }
    sheet.margins = [9., 11., 17., 13.];
    let [l, b, w, h] = sheet.printable();
    for (i, size) in sizes.iter().enumerate() {
        let p = place((size.w as f64, size.h as f64), &sheet);
        let turn = matches!(action, Automatic | FixedTray) && matches!(i, 1 | 3);
        if p.rotated != turn {
            return Err(format!("{action:?} page {i}: rotated={}, expected {turn}", p.rotated));
        }
        let [x, y, pw, ph] = p.rect;
        if x < l - 1e-6 || y < b - 1e-6 || x + pw > l + w + 1e-6 || y + ph > b + h + 1e-6 || (turn && pw < w - 1e-6) {
            return Err(format!("{action:?} page {i}: wrong fit {:?}", p.rect));
        }
    }
    // The writer's physical page 5 is twice its displayed size (/UserUnit).
    // Every output page must still be the preview sheet.
    let bytes = reader_ops::Bytes::open(&tab.path).map_err(|e| e.to_string())?;
    let doc = reader_ops::edit::open(std::sync::Arc::new(bytes), None, None).map_err(|e| e.to_string())?;
    let options = PrintOptions { sheet: Some(sheet), ..PrintOptions::all(sizes.len()) };
    let mut bytes = Vec::new();
    print_to(&doc, &options, &mut bytes).map_err(|e| e.to_string())?;
    let spool = reader_core::Document::from_bytes(bytes, None).map_err(|e| e.to_string())?;
    if spool.page_count() != sizes.len() || spool.page_sizes().iter().any(|s| (s.w as f64, s.h as f64) != (sheet.width, sheet.height)) {
        return Err(format!("{action:?}: spool paper differs from preview"));
    }
    key(rt, Key::Escape, Mods::default());
    if choice(rt).is_some() || Orientation::configured() != default {
        return Err("cancelled print left its choice behind".into());
    }
    Ok(())
}

impl Host for Printing {
    type App = Desktop;
    type Action = Action;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let path = dir.join("orientations.pdf");
        let mut pdf = Pdf::new();
        pdf.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
        pdf.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R] /Count 5 /MediaBox [0 0 600 600] /CropBox [10 20 410 520] >>");
        for (i, turn) in [0, 90, 180, 270].iter().enumerate() {
            pdf.str(3 + i, format!("<< /Type /Page /Parent 2 0 R /Rotate {turn} /Contents 8 0 R >>"));
        }
        pdf.str(7, "<< /Type /Page /Parent 2 0 R /CropBox [10 20 410 420] /UserUnit 2 /Contents 8 0 R >>");
        pdf.str(8, stream("1 0 0 rg 10 20 50 50 re f", ""));
        std::fs::write(&path, pdf.finish()).map_err(|e| Failure::assert(HOST, e.to_string()))?;
        let app = Desktop::start(dir)?;
        app.run(move |rt| {
            Orientation::set_auto(true);
            rt.state.open_path(path);
            settle(rt);
            Ok(snap(rt))
        }).map_err(|e| Failure::assert(HOST, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<(), Failure> {
        let planted = ctx.bug.as_deref() == Some(BUG);
        app.run(move |rt| {
            check(rt, action, planted)?;
            Ok(snap(rt))
        }).map(drop).map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for Printing {
    type State = ();
    type Action = Action;
    fn info(&self) -> TestInfo {
        TestInfo { id: HOST.into(), max_steps: Some(6), bug: Some(BUG.into()), ..Default::default() }
    }
    fn hosts(&self) -> Hosts { Hosts::new().host(HOST, Printing) }
    fn state(&self) {}
    fn choices(&self, _: &World<'_, ()>) -> Vec<Choice<Action>> {
        use Action::*;
        [Automatic, FixedPortrait, FixedLandscape, ChangeInPanel, FixedTray, ToggleDefault].into_iter().map(Choice::exact).collect()
    }
    fn act(&self, w: &mut World<'_, ()>, action: Action) -> Result<(), Failure> {
        w.send(HOST, action);
        Ok(())
    }
}
