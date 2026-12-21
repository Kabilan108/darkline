//! Entering presentation after Read exits: the first presented frame already shows the page's
//! real pixels (the page view's preview, reused before the full-size slide lands), never a black
//! stage with only the HUD. The host checks the first frame after F5 before the render worker can
//! land; --plant-bug removes the rendered preview so the old black first frame comes back.

use super::{DECK, Desktop, Rt, finish_tiles, key, name, settle, snap, write_fixtures};
use crate::common;
use reader_desktop::rune::{Key, Mods};
use serde::{Deserialize, Serialize};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-present-frame";
const BUG: &str = "desktop-ui-present-black-first-frame";

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum PresentAction {
    EnterRead,
    ExitRead,
    Present,
}

pub(super) struct PresentFrame;

struct PresentFrameHost;

/// The page presented by the first frame after Presentation, covered by one image instance.
fn check_first_frame(rt: &Rt) -> Result<(), String> {
    if !reader_desktop::present::is_active(&rt.state) {
        return Err("F5 did not enter presentation".into());
    }
    let (stage, _) = rt.presented("present").ok_or("the presentation layer is not drawn on its first frame")?;
    if stage[2] <= 0.0 || stage[3] <= 0.0 {
        return Err(format!("the presentation layer has a degenerate stage {stage:?}"));
    }
    let (page, expected) = {
        let tab = rt.state.tab().ok_or("no tab")?;
        let doc = tab.doc.as_ref().ok_or("no document")?;
        let page = reader_desktop::present::snapshot(&rt.state).ok_or("no presentation snapshot")?.page;
        let r = reader_desktop::present::page_rect(doc, page, [stage[2], stage[3]]);
        (page, [r.x, r.y, r.w, r.h])
    };
    let (rect, opacity) = rt.presented("present-page").ok_or("the first presentation frame has no page: the stage is black")?;
    if opacity < 0.999 {
        return Err(format!("the first presentation frame's page has opacity {opacity}"));
    }
    if (0..4).any(|i| (rect[i] - expected[i]).abs() > 2.0) {
        return Err(format!("the first presentation frame's page {rect:?} does not cover page {page} at {expected:?}"));
    }
    let scale = rt.state.scale;
    let want = [rect[0] * scale, rect[1] * scale, rect[2] * scale, rect[3] * scale];
    let tolerance = 2.0 * scale.max(1.0);
    let painted = rt.instances.iter().any(|inst| {
        inst.params[1] == reader_desktop::rune::render::KIND_IMAGE && (0..4).all(|i| (inst.rect[i] - want[i]).abs() <= tolerance)
    });
    if !painted {
        return Err(format!("the first presentation frame has no page image instance covering {want:?}"));
    }
    Ok(())
}

impl Host for PresentFrameHost {
    type App = Desktop;
    type Action = PresentAction;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        write_fixtures(&dir)?;
        let app = Desktop::start(dir.clone())?;
        app.run(move |rt| {
            rt.state.open_path(dir.join(name(DECK)));
            settle(rt);
            finish_tiles(&mut rt.state)?;
            settle(rt);
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: PresentAction, ctx: &HostCtx) -> Result<(), Failure> {
        let planted = ctx.bug.as_deref() == Some(BUG);
        app.run(move |rt| {
            match action {
                PresentAction::EnterRead => {
                    if !reader_desktop::reading::active(&rt.state) {
                        reader_desktop::reading::toggle(&mut rt.state);
                    }
                    settle(rt);
                }
                PresentAction::ExitRead => {
                    if reader_desktop::reading::active(&rt.state) {
                        reader_desktop::reading::toggle(&mut rt.state);
                    }
                    settle(rt);
                }
                PresentAction::Present => {
                    if planted {
                        // The old entry did not reuse the page view's preview: drop it as if the
                        // page view had never rendered the page.
                        let doc_id = rt.state.tab().and_then(|t| t.doc.as_ref()).map(|d| d.id());
                        if let Some(id) = doc_id {
                            rt.state.renderer.forget(id);
                        }
                        rt.state.tiles.clear();
                        rt.state.staged.clear();
                    }
                    #[cfg(target_os = "macos")]
                    key(rt, Key::Text("p".into()), Mods { cmd: true, alt: true, ..Mods::default() });
                    #[cfg(not(target_os = "macos"))]
                    key(rt, Key::Function(5), Mods::default());
                    check_first_frame(rt)?;
                }
            }
            Ok(snap(rt))
        })
        .map(drop)
        .map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for PresentFrame {
    type State = u8;
    type Action = PresentAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Entering presentation after Read exits: the first frame after F5 already covers the stage with the page's real pixels, not a black stage under the HUD".into()),
            max_steps: Some(3),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, PresentFrameHost)
    }

    fn state(&self) -> u8 {
        0
    }

    fn choices(&self, w: &World<'_, u8>) -> Vec<Choice<PresentAction>> {
        use PresentAction::*;
        match *w.state {
            0 => vec![Choice::exact(EnterRead)],
            1 => vec![Choice::exact(ExitRead)],
            2 => vec![Choice::exact(Present)],
            _ => Vec::new(),
        }
    }

    fn act(&self, w: &mut World<'_, u8>, action: PresentAction) -> Result<(), Failure> {
        w.send(HOST, action);
        *w.state += 1;
        Ok(())
    }
}
