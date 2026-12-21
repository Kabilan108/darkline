//! The native panels have a paper orientation, but no common way to offer Auto (in
//! particular the portal can't add controls). Ask once, before opening the system panel.

use crate::app::App;
use reader_core::Size;
use reader_i18n::t;
use reader_ops::print::{Scale, Sheet};
use rune::{El, Tx, row};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, SegmentedControl};

const KEY: &str = "print.auto-orientation";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Auto,
    Portrait,
    Landscape,
}

impl Orientation {
    pub fn configured() -> Self {
        if crate::config::switch(KEY).unwrap_or(true) { Self::Auto } else { Self::Portrait }
    }

    pub fn set_auto(on: bool) {
        crate::config::set(KEY, (!on).then_some(false));
    }

    /// `sizes` are the renderer's displayed sizes: crop and rotation (including edits)
    /// have already been applied. A square doesn't vote. Mixed jobs use portrait paper
    /// and `place` turns only the mismatched pages, always towards the same binding edge.
    pub fn layout(self, sizes: &[Size], selected: &[usize]) -> Layout {
        let landscape = match self {
            Self::Portrait => false,
            Self::Landscape => true,
            Self::Auto => {
                let mut wide = false;
                let mut consider = |s: &Size| {
                    wide |= s.w > s.h;
                    s.w >= s.h
                };
                let no_portrait = if selected.is_empty() {
                    sizes.iter().all(&mut consider)
                } else {
                    selected.iter().filter_map(|&i| sizes.get(i)).all(&mut consider)
                };
                no_portrait && wide
            }
        };
        Layout { landscape, mode: self }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// Suggested to the system exactly once, never written into the user's defaults.
    pub landscape: bool,
    pub mode: Orientation,
}

impl Layout {
    /// The final paper and margins always come from the dialog. A change there wins
    /// over Auto. On a fixed device with no orientation choice, keep fitting
    /// pages to the actual paper instead. Preview and spool use this same decision.
    pub fn sheet(self, mut paper: Sheet, can_choose: bool) -> Sheet {
        paper.auto_rotate = self.mode == Orientation::Auto && (!can_choose || (paper.width > paper.height) == self.landscape);
        paper.scale = Scale::Printable;
        paper
    }
}

pub fn dialog_open(s: &App) -> bool {
    s.print.choice.is_some()
}

fn cancel(s: &mut App) {
    s.print.choice = None;
}

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some((_, mode)) = s.print.choice else { return };
    let modes = [Orientation::Auto, Orientation::Portrait, Orientation::Landscape];
    let labels = [t::mobile_auto(), t::boxes_portrait(), t::boxes_landscape()];
    let control = SegmentedControl::new(&labels, modes.iter().position(|&m| m == mode))
        .label(t::boxes_orientation())
        .segment_key(0, "print-auto")
        .segment_key(1, "print-portrait")
        .segment_key(2, "print-landscape")
        .width(None)
        .on_pick(move |s: &mut App, i, _: &mut Tx| {
            if let Some((_, choice)) = &mut s.print.choice {
                *choice = modes[i];
            }
        })
        .build(k)
        .key("print-orientation")
        .grow(1.0);
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel).build(k).key("print-cancel"))
        .child(Button::new(t::script_continue()).variant(ButtonVariant::Submit).shortcut("↩").on_press(super::start).build(k).key("print-continue").default_button().autofocus());
    Dialog::new("print-options", t::print_orientation())
        .close_button(false)
        .description(t::print_orientation_about())
        .width(440.0)
        .fit()
        .open(true)
        .on_close(cancel)
        .child(row().w_full().px(16.0).child(control))
        .child(actions)
        .build(k, layer);
}
