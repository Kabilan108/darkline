//! Observe the handoff before the usual settling loop can hide bare paper or an exiting
//! workspace whose paper obscures the live page.
use super::{DECK, Desktop, FRAME, FORMS, MULTI, finish_tiles, key, name, primary_mod, settle, snap, write_fixtures};
use crate::common;
use reader_core::Rect;
use reader_desktop::{app::App, rune::{Key, Mods, render::KIND_IMAGE}, tiles};
use serde::{Deserialize, Serialize};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-page-frames";
const BUG: &str = "discard-tab-pixels";

pub(super) struct PageFrames;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action { Switch, Toggle, Open, Rotate, Night }

fn covered(s: &App) -> Result<(), String> {
    let tab = s.tab().ok_or("no active tab")?;
    let doc = tab.doc.as_ref().ok_or("missing document")?;
    let v = &tab.view;
    let theme = v.page_theme;
    let plan = tiles::plan_themed(doc, &v.layout, v.scroll, s.viewport, s.scale, theme, &|_| false);
    let view = Rect::from_xywh(v.scroll[0], v.scroll[1], s.viewport[0], s.viewport[1]);
    if plan.vis.is_empty() {
        return Err("no visible page".into());
    }
    for p in plan.vis {
        let preview = tiles::preview_key(&v.layout, doc.id(), p, doc.layer_generation()).with_theme(theme);
        let mut visible = plan.tiles.iter().filter(|k| k.page as usize == p && tiles::meets(k, v.layout.page_rect(p), &view, s.scale)).peekable();
        if !s.tiles.contains_key(&preview) && (visible.peek().is_none() || !visible.all(|k| s.tiles.contains_key(k))) {
            return Err(format!("page {p} has neither a preview nor complete tile coverage at handoff"));
        }
    }
    Ok(())
}

impl Host for PageFrames {
    type App = Desktop;
    type Action = Action;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        write_fixtures(&dir)?;
        let app = Desktop::start(dir.clone())?;
        app.run(move |rt| {
            rt.state.open_path(dir.join(name(FORMS)));
            rt.state.open_path(dir.join(name(MULTI)));
            settle(rt);
            finish_tiles(&mut rt.state)?;
            // Reproduce a restored background tab with no rendered pixels in either cache.
            let cold = rt.state.tabs[0].doc.as_ref().ok_or("no background document")?.id();
            rt.state.renderer.forget(cold);
            rt.state.tiles.retain(|k, _| k.doc != cold);
            Ok(snap(rt))
        }).map_err(|e| Failure::assert(HOST, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<(), Failure> {
        let planted = ctx.bug.as_deref() == Some(match action {
            Action::Switch => BUG,
            Action::Toggle => "retain-workspace",
            Action::Open => "discard-open-pixels",
            Action::Rotate => "discard-rotated-pixels",
            Action::Night => "discard-dark-pixels",
        });
        let deck = app.dir.join(name(DECK));
        app.run(move |rt| {
            let bodies = |rt: &super::Rt| rt.elements().into_iter().filter(|e| e.key.as_deref() == Some("body")).count();
            let mut retained = 0;
            if matches!(action, Action::Toggle) {
                let vertical = rt.state.tab_layout.vertical;
                if planted {
                    retained = bodies(rt);
                }
                key(rt, Key::Text("v".into()), Mods { shift: true, ..primary_mod() });
                if rt.state.tab_layout.vertical == vertical {
                    return Err("tab orientation did not change".into());
                }
                if rt.elements().iter().any(|e| e.exiting && e.path.split('/').any(|k| k == "tabs") && e.text.is_some()) {
                    return Err("outgoing tab labels overlap the new titlebar".into());
                }
            } else {
                // A blocking snapshot would hide an incomplete handoff. Check before
                // even the next poll can collect another tile.
                rt.state.settle = true;
                match action {
                    Action::Switch => rt.state.activate(0),
                    Action::Open => rt.state.open_path(deck),
                    Action::Rotate => {
                        let before = rt.state.tab().ok_or("no deck")?.view.layout.sizes[0];
                        reader_desktop::edit::rotate(&mut rt.state, 90);
                        let after = rt.state.tab().ok_or("no rotated deck")?.view.layout.sizes[0];
                        if before.w != after.h || before.h != after.w {
                            return Err("rotation did not change the page dimensions".into());
                        }
                    }
                    Action::Night => rt.state.set_dark_pages(rt.state.active, !rt.state.dark_pages()),
                    Action::Toggle => unreachable!(),
                }
                if planted {
                    tiles::let_go(&mut rt.state);
                }
                covered(&rt.state)?;
                rt.state.settle = false;
                rt.invalidate();
                rt.frame(FRAME);
            }
            let bodies = bodies(rt) + retained;
            if bodies != 1 || !rt.instances.iter().any(|i| i.params[1] == KIND_IMAGE) {
                return Err(format!("expected one workspace with page pixels, found {bodies} bodies"));
            }
            Ok(snap(rt))
        }).map(drop).map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for PageFrames {
    type State = usize;
    type Action = Action;
    fn info(&self) -> TestInfo {
        TestInfo { id: HOST.into(), max_steps: Some(6), bug: Some(BUG.into()), ..Default::default() }
    }
    fn hosts(&self) -> Hosts { Hosts::new().host(HOST, PageFrames) }
    fn state(&self) -> usize { 0 }
    fn choices(&self, w: &World<'_, usize>) -> Vec<Choice<Action>> {
        vec![Choice::exact(match *w.state {
            0 => Action::Switch,
            1 | 2 => Action::Toggle,
            3 => Action::Open,
            4 => Action::Rotate,
            _ => Action::Night,
        })]
    }
    fn act(&self, w: &mut World<'_, usize>, action: Action) -> Result<(), Failure> {
        *w.state += 1;
        w.send(HOST, action);
        Ok(())
    }
}
