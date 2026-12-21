//! Presenting, drawn: the page on screen over black, a `/Trans` transition's two layers as the
//! backend samples them each frame (`present::snapshot`), and the HUD capsule the pointer brings
//! up. Nothing here keeps the show's state: `present.rs` does, and this reads it.

use crate::app::App;
use crate::chrome::TNUM;
use crate::present::Snapshot;
use reader_core::{LayerPlan, LayerSource, MaskMode, PresentationEvent};
use reader_i18n::t;
use rune::time::Instant;
use rune::{Color, Cursor, Cx, Direction, El, Icon, LineCap, Pixels, PointerEvent, Shape, Transition, Tween, Tx, canvas, el, icon, row, text};
use rune_kit::Kit;
use rune_theme_opencode::icons as ic;
use std::cell::RefCell;
use std::time::Duration;

/// The stage's key: the whole window, the pages' coordinates.
const STAGE: &str = "present-stage";
/// The HUD: a capsule this high, its items one inset in all round, each a concentric capsule
/// (DESIGN.md: bars and pills), this far off the stage's foot.
const HUD_H: f32 = 44.0;
const INSET: f32 = 4.0;
const ITEM: f32 = HUD_H - 2.0 * INSET;
const GAP: f32 = 4.0;
const HUD_FOOT: f32 = 24.0;
/// The HUD leaves on a short fade; it comes back at once.
const HUD_FADE: Duration = Duration::from_millis(200);
/// The counter's and Exit's padding beside their words.
const COUNTER_PAD: f32 = 8.0;
const EXIT_PAD: f32 = 14.0;

/// What the view keeps between frames, on the UI thread: the HUD's fade once it hides, and the
/// last page drawn, kept up while the next one renders (DESIGN.md: keep the current view, never a
/// flash of placeholders). Let go once the presentation ends.
#[derive(Default)]
struct Held {
    shown: bool,
    fade: Option<(Tween<f32>, Instant)>,
    last: Option<Slide>,
}

#[derive(Clone)]
enum Slide {
    Image(Pixels),
    Paper(Color, (u32, u32)),
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
}

/// The presentation over the whole window, while there is one.
pub fn layer(s: &App, cx: &mut Cx<App>, layer: &mut Vec<El>) {
    let Some(snap) = crate::present::snapshot(s) else {
        HELD.with(|h| *h.borrow_mut() = Held::default());
        return;
    };
    let k = crate::chrome::kit(true);
    let reduced = cx.is_reduced_motion();
    let full = cx.is_full_screen();
    let stage = cx.layout_with(STAGE, |r| [r[2], r[3]]).unwrap_or_else(|| {
        let (w, h) = cx.window_size();
        [w, h]
    });
    let pages = stage_el(s, &snap, stage, reduced, full);
    // Reduce Motion and full screen reach the backend when they change, whatever the stage's size.
    let sync = el().key(format!("present-sync-{}{}", reduced as u8, full as u8)).size(0.0, 0.0).on_mount(move |s: &mut App, tx: &mut Tx| {
        let scale = tx.scale();
        crate::present::sync_stage(s, tx, stage, scale, reduced, full);
    });
    let hud = hud(&snap, k, reduced);
    let above = HUD_FOOT + if snap.hud_visible { HUD_H + 12.0 } else { 0.0 };
    // The link under the pointer, where it goes, at the stage's bottom-left.
    let pill = crate::nav::pill(s).map(|words| row().key("present-pill-lane").pin(Some(16.0), None, None, Some(above)).child(k.elevate(crate::chrome::note("present-pill".into(), &words, k), &k.elevation.floating)));
    // A document link that couldn't be followed: its error pill, above the HUD's place.
    let error = crate::chrome::gotor_pill(s, k).map(|p| el().key("present-error").pin(Some(0.0), None, Some(0.0), Some(HUD_FOOT + HUD_H + 12.0)).child(p));
    layer.push(
        el()
            .key("present")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(Color::BLACK)
            .role("dialog")
            .label(t::present())
            .instant_changes()
            .child(pages)
            .child(sync)
            .children(hud)
            .children(pill)
            .children(error),
    );
}

/// Seed the same hold used between slides with the page already rendered for the viewer.
/// Copy once: the viewer can return its pixel buffer to the renderer on a fullscreen resize.
fn opening_preview(s: &App, page: usize) -> Option<Slide> {
    let tab = s.tab()?;
    let doc = tab.doc.as_ref()?;
    let layout = &tab.view.layout;
    if page >= layout.len() {
        return None;
    }
    let key = crate::tiles::preview_key(layout, doc.id(), page, doc.layer_generation()).with_theme(tab.view.page_theme);
    let (w, h, rgba) = if let Some(shown) = s.tiles.get(&key) {
        let Some(px) = &shown.px else { return Some(Slide::Paper(shown.solid, (shown.w, shown.h))) };
        (shown.w, shown.h, px.rgba())
    } else {
        let tile = s.renderer.get(&key)?;
        if tile.solid.is_some() {
            return Some(Slide::Paper(crate::tiles::solid_color(tile.solid), (tile.bitmap.width, tile.bitmap.height)));
        }
        (tile.bitmap.width, tile.bitmap.height, tile.bitmap.data.clone())
    };
    (w > 0 && h > 0 && rgba.len() == w as usize * h as usize * 4).then(|| Slide::Image(Pixels::from_rgba(w, h, rgba)))
}

/// The stage: black, the page or the transition's layers on it. The pointer over it reveals the
/// HUD and finds links; a click follows one, or turns to the next page.
fn stage_el(s: &App, snap: &Snapshot, stage: [f32; 2], reduced: bool, full: bool) -> El {
    let mut shown: Vec<El> = Vec::new();
    if let Some(frame) = &snap.transition {
        for (i, l) in frame.layers.iter().enumerate() {
            if let Some(l) = l
                && let Some(px) = source(snap, l)
            {
                shown.extend(paint(i, px, l));
            }
        }
    }
    if shown.is_empty() {
        // Keep the page on screen while the full-size slide renders, including on entry.
        let slide = HELD.with(|h| {
            let mut h = h.borrow_mut();
            if let Some(px) = snap.current {
                h.last = Some(Slide::Image(px.clone()));
            } else if h.last.is_none() {
                h.last = opening_preview(s, snap.page);
            }
            h.last.clone()
        });
        shown.extend(slide.map(|slide| {
            let (sheet, size) = match slide {
                Slide::Image(px) => (el().pixels(&px), px.size()),
                Slide::Paper(color, size) => (el().fill(color), size),
            };
            let [x, y, w, h] = fit(size, stage);
            sheet.key("present-page").absolute(x, y).size(w, h).transition(Transition::none())
        }));
    }
    el()
        .key(STAGE)
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .clip_soft(0.0)
        .cursor(if snap.hover_link.is_some() { Cursor::Pointer } else { Cursor::Default })
        .on_layout_tx(move |s: &mut App, r: [f32; 4], tx: &mut Tx| {
            let scale = tx.scale();
            crate::present::sync_stage(s, tx, [r[2], r[3]], scale, reduced, full);
        })
        .on_pointer_move_local(|s: &mut App, p: PointerEvent, tx: &mut Tx| hover(s, p.x, p.y, tx))
        .on_press(|s: &mut App, tx: &mut Tx| match tx.press_point() {
            Some(p) => crate::present::click_at(s, tx, p.x, p.y),
            None => crate::present::step_event(s, tx, PresentationEvent::Next),
        })
        .children(shown)
}

/// The pointer over the stage: the HUD shown and the link under it found; the view runs again
/// only when either changed.
fn hover(s: &mut App, x: f32, y: f32, tx: &mut Tx) {
    let seen = |s: &App| crate::present::snapshot(s).map(|v| (v.hud_visible, v.hover_link.cloned()));
    let before = seen(s);
    crate::present::hover_at(s, tx, x, y);
    if seen(s) == before {
        tx.live_only();
    }
}

/// The image a layer draws: the old page, or the new one (through its reveal mask for Dissolve,
/// Glitter and the diagonal Wipe, painted over the old).
fn source<'a>(snap: &Snapshot<'a>, l: &LayerPlan) -> Option<&'a Pixels> {
    match l.source {
        LayerSource::Old => snap.old,
        LayerSource::New if l.mask != MaskMode::None => snap.mask,
        LayerSource::New => snap.new,
    }
}

/// One layer of a transition's frame: its rect moved by its offset and scaled about its centre,
/// at its opacity, and cut to its clips (Split, Blinds, Box, Wipe, Push, Cover, Uncover), each
/// clip a box of its own with the page placed inside it where it falls on the stage.
fn paint(i: usize, px: &Pixels, l: &LayerPlan) -> Vec<El> {
    let opacity = l.opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 || l.rect.is_empty() {
        return Vec::new();
    }
    let r = l.rect;
    let k = if l.scale.is_finite() && l.scale > 0.0 { l.scale } else { 1.0 };
    let (w, h) = (r.w * k, r.h * k);
    let (x, y) = (r.x + l.offset[0] + (r.w - w) * 0.5, r.y + l.offset[1] + (r.h - h) * 0.5);
    let image = |key: String, x: f32, y: f32| el().key(key).absolute(x, y).size(w, h).pixels(px).transition(Transition::none());
    let n = (l.clip_count as usize).min(l.clips.len());
    if n == 0 {
        return vec![image(format!("present-layer-{i}"), x, y).opacity(opacity)];
    }
    l.clips[..n]
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_empty())
        .map(|(j, c)| {
            el().key(format!("present-layer-{i}-{j}"))
                .absolute(c.x, c.y)
                .size(c.w, c.h)
                .clip_soft(0.0)
                .opacity(opacity)
                .transition(Transition::none())
                .child(image(format!("present-layer-{i}-{j}-page"), x - c.x, y - c.y))
        })
        .collect()
}

/// A page `size` pixels large, whole, aspect-fit and centred on `stage` (`present::page_rect`).
fn fit(size: (u32, u32), stage: [f32; 2]) -> [f32; 4] {
    let (sw, sh) = (stage[0].max(1.0), stage[1].max(1.0));
    let (pw, ph) = (size.0.max(1) as f32, size.1.max(1) as f32);
    let k = (sw / pw).min(sh / ph);
    let (w, h) = (pw * k, ph * k);
    [(sw - w) * 0.5, (sh - h) * 0.5, w, h]
}

/// The HUD: Previous, the page counter, Next, Pause or Resume when the pages advance on their
/// own, and Exit, in one capsule near the stage's foot. It shows at once and leaves on a short
/// fade (at once under Reduce Motion); hovering it holds it and the countdown, whose time left
/// drains along its foot.
fn hud(snap: &Snapshot, k: &Kit, reduced: bool) -> Option<El> {
    let fade = HELD.with(|h| {
        let mut h = h.borrow_mut();
        if snap.hud_visible {
            (h.shown, h.fade) = (true, None);
            return Some(None);
        }
        if h.shown {
            h.shown = false;
            h.fade = (!reduced).then(|| (Tween::linear(1.0, 0.0, HUD_FADE), Instant::now()));
        }
        // Gone once faded: a later run of the view drops it.
        if h.fade.as_ref().is_some_and(|(_, at)| at.elapsed() > HUD_FADE * 2) {
            h.fade = None;
        }
        h.fade.as_ref().map(|(tween, _)| Some(tween.clone()))
    })?;
    let c = &k.c;
    let count_font = k.ty.ui_medium.features(TNUM);
    // As wide as the widest count the document has, so the capsule never changes size.
    let digits = snap.page_count.max(1).to_string().len();
    let widest = format!("{0} / {0}", "8".repeat(digits));
    let counter_w = rune::text::measure(&widest, &[], count_font, None).0.ceil() + 2.0 * COUNTER_PAD;
    let exit_words = t::exit_presentation();
    let exit_w = rune::text::measure(exit_words, &[], k.ty.ui_medium, None).0.ceil() + 2.0 * EXIT_PAD;
    let icons = if snap.has_auto_advance { 3.0 } else { 2.0 };
    let w = 2.0 * INSET + icons * ITEM + counter_w + exit_w + (icons + 1.0) * GAP;
    let counter = row()
        .key("present-counter")
        .w(counter_w)
        .h(ITEM)
        .center()
        .child(text(format!("{} / {}", snap.page + 1, snap.page_count)).font(count_font).color(c.text_base).dir(Direction::Ltr));
    let pause = snap.has_auto_advance.then(|| {
        let (glyph, words) = if snap.is_paused { (&crate::media::PLAY, t::resume_auto_advance()) } else { (&crate::media::PAUSE, t::pause_auto_advance()) };
        button("present-pause", glyph, words, k, |s, tx| crate::present::step_event(s, tx, PresentationEvent::TogglePause))
    });
    // Exit, the trailing action: an item like the rest, in the primary style.
    let exit = row()
        .key("present-exit")
        .w(exit_w)
        .h(ITEM)
        .radius(ITEM / 2.0)
        .center()
        .fill(c.bg_icon_button_contrast)
        .role("button")
        .label(exit_words.to_string())
        .focusable(false)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut App, tx: &mut Tx| crate::present::exit(s, tx))
        .child(text(exit_words).font(k.ty.ui_medium).color(c.submit_fg));
    // The auto-advance's time left, along the foot, held while paused.
    let line = snap.auto_advance_progress.filter(|_| snap.has_auto_advance).map(|p| {
        let left = (1.0 - p).clamp(0.0, 1.0);
        let shape = Shape::new().stroke_with(vec![[0.0, 1.0], [w, 1.0]], false, 2.0, LineCap::Butt, c.bg_accent);
        let trim = Tween::linear([0.0, left], [0.0, left], Duration::ZERO);
        el().key("present-countdown").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).clip_rounded(HUD_H / 2.0).child(canvas(shape).size(w, 2.0).pin(Some(0.0), None, None, Some(0.0)).live_trim(&trim))
    });
    let bar = row()
        .key("present-hud")
        .w(w)
        .h(HUD_H)
        .padding(INSET)
        .gap(GAP)
        .center_y()
        .radius(HUD_H / 2.0)
        .fill(c.bg_base.alpha(0.92))
        .border(1.0, c.border_base)
        .dir(Direction::Ltr)
        .role("group")
        .label(t::present())
        .on_hover_change(|s: &mut App, inside: bool, tx: &mut Tx| crate::present::step_event(s, tx, PresentationEvent::HudHover(inside)))
        // A press between its items is the HUD's, not a page turn.
        .on_press(|_: &mut App| {})
        .child(button("present-prev", &ic::CHEVRON_LEFT, t::previous_slide(), k, |s, tx| crate::present::step_event(s, tx, PresentationEvent::Prev)))
        .child(counter)
        .child(button("present-next", &ic::CHEVRON_RIGHT, t::next_slide(), k, |s, tx| crate::present::step_event(s, tx, PresentationEvent::Next)))
        .children(pause)
        .child(exit)
        .children(line);
    let lane = row().key("present-hud-lane").pin(Some(16.0), None, Some(16.0), Some(HUD_FOOT)).justify_center().child(k.elevate(bar, &k.elevation.floating));
    Some(match fade {
        // Leaving: drawn fading, the pointer passing through to the stage.
        Some(tween) => lane.live_opacity(&tween).inert(),
        None => lane,
    })
}

/// A HUD icon button: a capsule the item's height, its tooltip naming the action and the same
/// accessible label.
fn button(key: &'static str, glyph: &'static Icon, words: &str, k: &Kit, then: fn(&mut App, &mut Tx)) -> El {
    el()
        .key(key)
        .size(ITEM, ITEM)
        .radius(ITEM / 2.0)
        .center()
        .role("button")
        .label(words.to_string())
        .help(words.to_string())
        .focusable(false)
        .cursor(Cursor::Pointer)
        .hover_fill(k.c.pressed)
        .on_press(then)
        .child(icon(glyph, 16.0).color(k.c.icon_base))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page fills the stage's height or width, whole and centred.
    #[test]
    fn a_page_fits_the_stage_centred() {
        assert_eq!(fit((600, 800), [1200.0, 800.0]), [300.0, 0.0, 600.0, 800.0]);
        assert_eq!(fit((1600, 900), [800.0, 900.0]), [0.0, 225.0, 800.0, 450.0]);
    }
}