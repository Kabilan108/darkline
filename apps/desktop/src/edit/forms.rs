//! Filling forms: the document's AcroForm fields, washed in the accent, take clicks and keys
//! where they sit on the page. A text field is typed in place; a check box or radio button
//! changes on a click or Space; a combo or list box opens its options in a `Menu`. Tab and ⇧Tab go
//! through the fields in the form's order, as Next form field and Previous form field do from the
//! palette. Each change is one `Op::SetFields` (one undo), whose appearances reader-ops draws, so
//! the preview, other readers and printing show the same.
//!
//! A form with scripts runs them (src/js.rs) as it's filled: focus and blur, each keystroke, the
//! commit (keystroke, validation, the form's calculations, formatting) as one `Op::UpdateForm`,
//! check boxes, choices and push buttons. A value its scripts refuse stays in the editor as typed,
//! with the field outlined and the reason under it in the danger colour, until it's changed or
//! Esc goes back (DESIGN.md: errors). Hidden fields and those not shown take no clicks or keys.

use crate::app::App;
use reader_core::LinkTarget;
#[cfg(feature = "fs")]
pub(crate) use reader_ops::edit::certificate::fields_with_signatures as fields;
#[cfg(not(feature = "fs"))]
pub(crate) use reader_ops::edit::forms::fields;
use reader_ops::edit::forms::{self, FormField, Kind, Value};
use reader_ops::edit::Op;
use rune::{Color, Cursor, El, TextEdit, Tx, el, text_input};
use rune_kit::{Kit, Menu, MenuItem};

#[derive(Default)]
pub struct State {
    /// The field being filled: tab id, index into the tab's fields, widget.
    pub focus: Option<(u64, usize, usize)>,
    /// The field filled last, which the palette's Next and Previous form field go on from (the
    /// palette took focus from it).
    last: Option<(u64, usize, usize)>,
    /// A text field's value as it's typed.
    pub text: TextEdit,
    /// The text as its keystroke script last let it be (what a refused keystroke goes back to).
    typed: String,
    /// The focused combo or list box shows its options.
    pub choosing: bool,
    /// The tab whose certification was read, and its level (`forms::certification`).
    pub(super) certified: Option<(u64, Option<u8>)>,
    /// The widget the pointer is over (tab id, field, widget), for its `/AA /E` and `/AA /X`.
    pub hover: Option<(u64, usize, usize)>,
}

/// While a field of a certified document is being filled: that filling may invalidate the
/// certification (at level 1, it does).
///
/// The level comes from `forms::certification`, which only checks the signature dictionary's
/// structure. Inspecting a signature separately checks what it covers.
pub fn pill(s: &App) -> Option<String> {
    let tab = s.tab()?;
    let (fi, wi) = focused(s)?;
    if tab.edit.fields[fi].widgets[wi].signed {
        return None;
    }
    match s.edit.fm.certified.filter(|c| c.0 == tab.id)?.1? {
        1 => Some(reader_i18n::t::form_certified_locked().to_string()),
        _ => Some(reader_i18n::t::form_certified().to_string()),
    }
}

/// A text field has the keys (what's typed isn't its value until it's committed), or a choice's
/// options are open: the form isn't at rest. A check box or button with the keys is.
pub(super) fn typing(s: &App) -> bool {
    let Some((tab, fi, _)) = s.edit.fm.focus else { return false };
    s.edit.fm.choosing || s.tabs.iter().find(|t| t.id == tab).and_then(|t| t.edit.fields.get(fi)).is_some_and(|f| matches!(f.kind, Kind::Text { .. }))
}

/// The form fields and presence of scripts and signatures, read on the opening worker.
pub fn load(doc: &reader_core::Document, path: &std::path::Path) -> (Vec<FormField>, bool, bool) {
    let Ok(d) = super::open_edit(doc, path) else { return (vec![], false, reader_ops::edit::EditDoc::has_doc_mdp(doc)) };
    let t0 = rune::time::now();
    let actions = reader_ops::action::document_actions(&d);
    let scripts = !actions.names.is_empty() || !actions.scripts.is_empty();
    if std::env::var_os(crate::brand::env_var("TRACE")).is_some() {
        eprintln!("trace: form: scripts {} ({} found) in {:.1} ms", if scripts { "present" } else { "none" }, actions.names.len() + actions.scripts.len(), t0.elapsed().as_secs_f32() * 1000.0);
    }
    (fields(&d), scripts, d.is_signed())
}

/// The saved revision decides which signatures are allowed. Keep the editor's field and
/// annotation references for subsequent edits; signable field names are unique.
#[cfg(feature = "fs")]
pub(super) fn refresh_targets(ed: &super::Editor, path: &std::path::Path, fields: &mut [FormField]) {
    let Some(Ok(saved)) = ed.saved_pdf() else { return };
    if !fields.iter().any(|f| f.kind == Kind::Signature) {
        return;
    }
    let Ok(doc) = super::open_edit(saved, path) else { return };
    let targets: std::collections::HashMap<_, _> = self::fields(&doc).into_iter()
        .filter(|f| f.kind == Kind::Signature)
        .map(|f| (f.name, f.widgets))
        .collect();
    for f in fields.iter_mut().filter(|f| f.kind == Kind::Signature) {
        let widgets = targets.get(&f.name);
        for (i, widget) in f.widgets.iter_mut().enumerate() {
            widget.signable = widgets.and_then(|w| w.get(i)).is_some_and(|w| w.signable);
        }
    }
}

/// A visible widget can take input for filling, signing or inspecting a signature.
fn interactive(s: &App, fi: usize, wi: usize) -> bool {
    field(s, fi).is_some_and(|f| f.widgets.get(wi).is_some_and(|w| f.accepts_input(w)))
}

fn focused(s: &App) -> Option<(usize, usize)> {
    in_view(s, s.edit.fm.focus)
}

/// Field `f`'s field and widget, if it's one of the document in view's.
fn in_view(s: &App, f: Option<(u64, usize, usize)>) -> Option<(usize, usize)> {
    let tab = s.tab()?;
    f.filter(|f| f.0 == tab.id).map(|f| (f.1, f.2)).filter(|&(fi, wi)| tab.edit.fields.get(fi).is_some_and(|f| wi < f.widgets.len()))
}

/// A field to fill in the document in view, drawn where it takes the keyboard (not under a tool
/// putting something on the page, nor while reading): Next form field and Previous form field.
pub fn has_fillable(s: &App) -> bool {
    s.tab().is_some_and(|t| t.edit.fields.iter().any(|f| f.widgets.iter().any(|w| f.accepts_input(w))))
        && !super::markup::busy(s)
        && !crate::reading::active(s)
}

/// The keyboard is on the field being filled, its editor or its widget: the form's keys come
/// before the field's and Rune's Tab (`keymap.rs`).
pub fn keyboard_on(s: &App, tx: &Tx) -> bool {
    let Some((fi, wi)) = focused(s) else { return false };
    tx.focused().is_some_and(|k| field(s, fi).is_some_and(|f| k == key(f, fi, wi)))
}

/// What widget `wi` of field `f` (`fi`) is keyed as on the page: a text field's editor
/// while it's being filled.
fn key(f: &FormField, fi: usize, wi: usize) -> String {
    if matches!(f.kind, Kind::Text { .. }) { format!("form-text-{fi}-{wi}") } else { format!("form-{fi}-{wi}") }
}

fn field(s: &App, fi: usize) -> Option<&FormField> {
    s.tab()?.edit.fields.get(fi)
}

/// The invitation is part of the viewer, never the PDF appearance. At small zooms
/// keep the pen alone, and leave even that out when the field is too small.
#[cfg(feature = "fs")]
fn signing_target(b: El, name: &str, width: f32, height: f32, paper: &Kit) -> El {
    let words = reader_i18n::t::sign_here();
    let label = if name.is_empty() { words.to_owned() } else { format!("{words} · {name}") };
    let mut b = b.label(label.clone()).help(label).center().hover_fill(paper.c.bg_accent.alpha(0.18));
    let pen = 14.0;
    if width >= pen + 4.0 && height >= pen + 4.0 {
        let mut prompt = rune::row().gap(4.0).center_y().a11y_hidden().child(rune::icon(&super::sign::SIGN, pen).color(paper.c.icon_accent));
        let font = paper.ty.small_medium;
        let (w, h) = rune::text::measure(words, &[], font, None);
        if width >= pen + 4.0 + w.ceil() + 8.0 && height >= h.ceil() + 4.0 {
            prompt = prompt.child(rune::text(words).font(font).color(paper.c.text_accent));
        }
        b = b.child(prompt);
    }
    b
}

/// The fields on page `i` at zoom `z`: an accent wash, the focused one ringed; a text field being
/// filled is typed in where it is. With the document's scripts running, its push buttons take
/// clicks too.
pub fn overlay(s: &App, i: usize, z: f32, paper: &Kit, mut e: El) -> El {
    let Some(tab) = s.tab() else { return e };
    // Always fillable, but while a tool puts something on the page (Drawing, a note to place).
    if tab.edit.fields.is_empty() || super::markup::busy(s) {
        return e;
    }
    let wash = Color { a: 0.10, ..paper.c.bg_accent };
    let focus = focused(s);
    let buttons = crate::js::active(s);
    for (fi, f) in tab.edit.fields.iter().enumerate() {
        for (wi, w) in f.widgets.iter().enumerate() {
            if w.page != Some(i) || !w.is_visible() {
                continue;
            }
            // A push button takes a click while its scripts run, or when it carries an action of
            // its own (a layer switch, a sound, a page) — even in a document with no scripts.
            // The field's actions include its widgets' `/A` and `/AA`, split fields included.
            let button = f.kind == Kind::PushButton && !f.read_only && !w.read_only && (buttons || !f.actions.is_empty());
            // A push button that takes no click is drawn by the page alone, not washed as a field.
            if !button && !f.accepts_input(w) {
                continue;
            }
            let r = w.rect;
            let (x, y, ww, hh) = (r[0] as f32 * z, r[1] as f32 * z, (r[2] - r[0]) as f32 * z, (r[3] - r[1]) as f32 * z);
            let label = f.label.clone().unwrap_or_else(|| f.name.clone());
            if button {
                // A push button draws itself: it only takes the click, for its scripts.
                e = e.child(
                    el()
                        .key(format!("form-{fi}-{wi}"))
                        .role("button")
                        .label(label)
                        .absolute(x, y)
                        .size(ww, hh)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut App, tx: &mut Tx| click_button(s, fi, wi, tx)),
                );
                continue;
            }
            if focus == Some((fi, wi)) && matches!(f.kind, Kind::Text { .. }) {
                let multiline = matches!(f.kind, Kind::Text { multiline: true, .. });
                let refused = crate::js::error_for(s, &f.name);
                // The core's size, as the field's appearance sets what's typed (its /DA size, else fitted).
                let pt = tab.edit.editor.as_ref().map_or(12.0, |ed| forms::text_size(&ed.doc, f, w, &s.edit.fm.text.text) as f32);
                let style = rune::TextStyle { size: pt * z, line_height: 0.0, ..paper.ty.ui };
                let mut input = text_input(&s.edit.fm.text, style)
                    .key(format!("form-text-{fi}-{wi}"))
                    .label(label)
                    .absolute(x, y)
                    .size(ww, hh)
                    // The appearance's own 2 pt padding (reader-ops' `pad`), all round.
                    .px(2.0 * z)
                    .py(2.0 * z)
                    .fill(paper.c.bg_base)
                    // A value the field's script refused: its outline in the danger colour, as the
                    // words under it (DESIGN.md: errors); `danger.border` is a tint for a danger fill.
                    .border(1.5, if refused.is_some() { paper.c.danger.fg } else { paper.c.border_focus })
                    .color(paper.c.text_base)
                    .caret(paper.c.text_base, paper.selection())
                    .on_edit(|s: &mut App| &mut s.edit.fm.text)
                    .on_input_change(|s: &mut App, _tx: &mut Tx| keystroke(s))
                    .on_focus_change(move |s: &mut App, on, _tx: &mut Tx| {
                        if !on && s.edit.fm.focus.is_some_and(|f| (f.1, f.2) == (fi, wi)) && leave(s, 1) {
                            s.edit.fm.focus = None;
                        }
                    });
                // A password field is typed masked, as it's drawn once committed.
                if matches!(f.kind, Kind::Text { password: true, .. }) {
                    input = input.secure();
                }
                // No more characters than the field's MaxLen: the field keeps it, typing, pastes
                // and an input method's commit alike.
                if let Some(n) = f.max_len.filter(|n| *n > 0) {
                    input = input.max_len(n);
                }
                if multiline {
                    input = input.on_submit(|s: &mut App, _tx: &mut Tx| s.edit.fm.text.insert("\n"));
                } else {
                    // Its line centred, as the appearance draws it once committed: typing in it
                    // and leaving it, the words don't jump.
                    input = input.single_line().align_y(rune::Align::Center).on_submit(|s: &mut App, _tx: &mut Tx| {
                        if leave(s, 2) {
                            s.edit.fm.focus = None;
                        }
                    });
                }
                e = e.child(input);
                // Why the value was refused, under the field (its words on the paper they sit on).
                if let Some(words) = refused {
                    let words = crate::chrome::inline_error(&format!("form-error-{fi}-{wi}"), words.to_string(), paper);
                    e = e.child(el().key(format!("form-error-box-{fi}-{wi}")).absolute(x, y + hh + 6.0).w(ww.max(240.0)).px(6.0).py(3.0).radius(6.0).fill(paper.c.bg_base).child(words.w_full()));
                }
                continue;
            }
            let (role, cursor) = match f.kind {
                Kind::Text { .. } => ("textbox", Cursor::Text),
                Kind::Check => ("checkbox", Cursor::Pointer),
                Kind::Radio => ("radio", Cursor::Pointer),
                Kind::Signature => ("button", Cursor::Pointer),
                _ => ("combobox", Cursor::Pointer),
            };
            let b = el()
                .key(format!("form-{fi}-{wi}"))
                .role(role)
                .absolute(x, y)
                .size(ww, hh)
                .fill(if w.signed { Color::TRANSPARENT } else { wash })
                .cursor(cursor)
                .on_press(move |s: &mut App, tx: &mut Tx| press(s, fi, wi, tx));
            #[cfg(feature = "fs")]
            let mut b = if w.signed {
                let words = reader_i18n::t::signature_details();
                let label = if label.is_empty() { words.to_owned() } else { format!("{words} · {label}") };
                b.label(label.clone()).help(label).hover_fill(wash)
            } else if w.signable {
                signing_target(b, &label, ww, hh, paper)
            } else {
                b.label(label)
            };
            #[cfg(not(feature = "fs"))]
            let mut b = b.label(label);
            // A text field's focus is its editor's, which takes this one's place.
            if role != "textbox" {
                b = b
                    .focusable(true)
                    .tab_index(-1)
                    .focus_ring(2.0, 1.0, paper.c.border_focus)
                    .on_focus_change(move |s: &mut App, on, _tx: &mut Tx| {
                        if !on && !s.edit.fm.choosing && s.edit.fm.focus.is_some_and(|f| (f.1, f.2) == (fi, wi)) {
                            blurred(s, fi);
                            s.edit.fm.focus = None;
                        }
                    });
            }
            if focus == Some((fi, wi)) {
                b = b.border(1.5, paper.c.border_focus);
                if s.edit.fm.choosing {
                    // The options' anchor (rune-kit keys a menu's trigger so).
                    b = b.child(el().key("form-choice-trigger").w_full().h_full());
                }
            }
            e = e.child(b);
        }
    }
    e
}

/// The pointer over the pages: the widget under it, for its `/AA /E` and `/AA /X` scripts.
/// Whether the hovered widget changed (or a script ran).
pub fn hover(s: &mut App, x: f32, y: f32) -> bool {
    if super::markup::busy(s) || s.edit.cr.on {
        return leave_hover(s);
    }
    let Some(tab) = s.tab() else { return leave_hover(s) };
    let tab_id = tab.id;
    let mut hit = None;
    if !tab.view.layout.is_empty() {
        let (page, pt) = tab.view.layout.to_page(reader_core::Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y));
        let pt = [pt.x as f64, pt.y as f64];
        for (fi, f) in tab.edit.fields.iter().enumerate() {
            let button = f.kind == Kind::PushButton && !f.read_only;
            for (wi, w) in f.widgets.iter().enumerate() {
                if w.page != Some(page) || w.read_only || w.signed || !w.is_visible() || (!button && !f.accepts_input(w)) {
                    continue;
                }
                let r = w.rect;
                if pt[0] >= r[0] && pt[0] <= r[2] && pt[1] >= r[1] && pt[1] <= r[3] {
                    hit = Some((fi, wi, f.name.clone()));
                }
            }
        }
    }
    let new = hit.map(|(fi, wi, _)| (tab_id, fi, wi));
    if s.edit.fm.hover == new {
        return false;
    }
    let old = std::mem::replace(&mut s.edit.fm.hover, new);
    if let Some((_, ofi, _)) = old.filter(|h| h.0 == tab_id)
        && let Some(name) = field(s, ofi).filter(|f| crate::js::handles(f, "X")).map(|f| f.name.clone())
    {
        crate::js::hovered(s, &name, false);
    }
    if let Some((_, fi, _)) = new
        && let Some(name) = field(s, fi).filter(|f| crate::js::handles(f, "E")).map(|f| f.name.clone())
    {
        crate::js::hovered(s, &name, true);
    }
    true
}

/// The pointer left the page under a tool or the tab: the widget it was over gets its Mouse Exit.
fn leave_hover(s: &mut App) -> bool {
    let Some((id, fi, _)) = s.edit.fm.hover.take() else { return false };
    if s.tab().is_some_and(|t| t.id == id)
        && let Some(name) = field(s, fi).filter(|f| crate::js::handles(f, "X")).map(|f| f.name.clone())
    {
        crate::js::hovered(s, &name, false);
    }
    true
}
/// The focused combo or list box's options.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if !s.edit.fm.choosing {
        return;
    }
    let Some((fi, _)) = focused(s) else { return };
    let Some(f) = field(s, fi) else { return };
    let chosen = match &f.value {
        Value::Choice(c) => c.clone(),
        _ => vec![],
    };
    let mut m = Menu::new("form-choice").label(f.label.clone().unwrap_or_else(|| f.name.clone())).open(true).on_close(|s: &mut App| s.edit.fm.choosing = false);
    for (n, (export, shown)) in f.options.iter().enumerate() {
        m = m.item(MenuItem::new(shown.clone()).key(format!("form-opt-{n}")).checked(chosen.contains(export)).on_select(move |s: &mut App| choose(s, fi, n)));
    }
    let _ = m.build(k, layer);
}

// ---- Acting ----

fn press(s: &mut App, fi: usize, wi: usize, tx: &mut Tx) {
    if !interactive(s, fi, wi) {
        return;
    }
    if focused(s).is_some_and(|f| f != (fi, wi)) && !leave(s, 1) {
        // The field left has a value its scripts refused: it keeps the keys until it's fixed.
        refocus(s, tx);
        return;
    }
    let Some(f) = field(s, fi) else { return };
    let name = f.name.clone();
    let toggle = matches!(f.kind, Kind::Check | Kind::Radio);
    let signing = f.kind == Kind::Signature;
    // Inspecting signed content is a reader action. Do not let a field's
    // own scripts redirect inspection or change the document before it.
    let inspect = f.widgets.get(wi).is_some_and(|w| w.signed);
    if !inspect {
        crate::js::pressed(s, &name, true);
    }
    // A click on a signature sends the keys straight to the dialog.
    focus(s, fi, wi, (!signing).then_some(tx));
    // A check box or radio button lets its toggle run the widget's `/A` (else `/AA /U`) after the
    // new value is in: a Mouse Up here would run it before the value changed, or twice.
    if !toggle && !inspect {
        crate::js::pressed(s, &name, false);
    }
    if focused(s) == Some((fi, wi)) {
        act(s);
    }
}

/// A push button's click: its scripts (down, `/A` else `/AA /U`, up) when they run, then every
/// non-script action the widget carries (a layer switch, a sound, a named command, a page or a
/// file), through the same dispatcher a link uses. A script target is never run twice: the
/// script session already ran it.
fn click_button(s: &mut App, fi: usize, wi: usize, tx: &mut Tx) {
    let place = field(s, fi).and_then(|f| f.widgets.get(wi)).and_then(|w| w.page.map(|p| (p, w.annot.num)));
    let active = crate::js::active(s);
    if active {
        crate::js::clicked(s, fi);
    }
    let Some((page, annot)) = place else { return };
    let mut targets = s.tab().and_then(|t| t.doc.as_ref()).map_or_else(Vec::new, |d| d.widget_actions(page, annot));
    if active {
        // The `/A` (else `/AA /U`) script `js::clicked` just ran is the first target when it is
        // one; a script later in a `/Next` chain was not run, and runs here.
        if matches!(targets.first(), Some(LinkTarget::JavaScript(_))) {
            targets.remove(0);
        }
    } else {
        // No scripts run here: the scripts in the chain stay undone, the rest still act.
        targets.retain(|t| !matches!(t, LinkTarget::JavaScript(_)));
    }
    if !targets.is_empty() {
        crate::nav::follow_targets(s, tx, page, &targets);
    }
}
/// Focus widget `wi` of field `fi`: a text field takes its value to type over.
fn focus(s: &mut App, fi: usize, wi: usize, tx: Option<&mut Tx>) {
    if !interactive(s, fi, wi) {
        return;
    }
    let Some(tab) = s.tab() else { return };
    let id = tab.id;
    let Some(f) = tab.edit.fields.get(fi) else { return };
    let text = matches!(f.kind, Kind::Text { .. });
    let inspect = f.widgets[wi].signed;
    let refocused = s.edit.fm.focus == Some((id, fi, wi));
    if s.trace {
        eprintln!("trace: form field {fi}/{wi} focused: {} {:?}", f.name, f.widgets.get(wi).map(|w| (w.page, w.rect)));
    }
    if let (true, false, Value::Text(t)) = (text, refocused, &f.value) {
        let t = t.clone();
        let n = t.len();
        s.edit.fm.text = TextEdit::new(t.clone());
        s.edit.fm.text.set_selection(0, n);
        s.edit.fm.text.focused = true;
        s.edit.fm.typed = t;
    }
    // A text field is typed at the size the core sets it at, read from the document as edited: its
    // editor opened now (its first value would open it).
    if text {
        let _ = super::editor(s);
    }
    // Whether the document is certified, read once per tab when filling starts.
    if !inspect && s.edit.fm.certified.is_none_or(|c| c.0 != id) {
        let level = match s.tab().and_then(|t| t.edit.editor.as_ref()) {
            Some(ed) => forms::certification(&ed.doc),
            None => s.tab().and_then(|t| super::open_edit(t.doc.as_ref()?, &t.path).ok()).and_then(|d| forms::certification(&d)),
        };
        s.edit.fm.certified = Some((id, level));
    }
    s.edit.fm.focus = Some((id, fi, wi));
    s.edit.fm.last = s.edit.fm.focus;
    s.edit.fm.choosing = false;
    let Some(f) = field(s, fi) else { return };
    if let Some(tx) = tx {
        tx.focus_when_shown(key(f, fi, wi), true);
    }
    if !refocused && !inspect {
        let name = f.name.clone();
        crate::js::focused(s, &name);
    }
}

/// A document script's `setFocus`: the field named `name`, at its first widget that takes input,
/// scrolled into view.
pub fn focus_named(s: &mut App, name: &str, tx: &mut Tx) {
    let Some(fi) = s.tab().and_then(|t| t.edit.fields.iter().position(|f| f.name == name)) else { return };
    let Some(wi) = field(s, fi).and_then(|f| (0..f.widgets.len()).find(|&wi| interactive(s, fi, wi))) else { return };
    if focused(s).is_some_and(|f| f != (fi, wi)) && !leave(s, 0) {
        refocus(s, tx);
        return;
    }
    focus(s, fi, wi, Some(tx));
    reveal(s, fi, wi);
}

/// The keys back to the field being filled (its value was refused and it stays).
fn refocus(s: &mut App, tx: &mut Tx) {
    if let Some((fi, wi)) = focused(s)
        && let Some(f) = field(s, fi)
    {
        tx.focus_when_shown(key(f, fi, wi), false);
    }
}

/// What a click or Space does to the focused field: a check box flips, a radio button is chosen,
/// a combo or list box opens, a signature is inspected or an empty field signed.
pub fn act(s: &mut App) {
    let Some((fi, wi)) = focused(s) else { return };
    let Some(f) = field(s, fi) else { return };
    #[cfg(feature = "fs")]
    if f.kind == Kind::Signature && interactive(s, fi, wi) {
        let (name, annot) = (f.name.clone(), f.widgets[wi].annot);
        if f.widgets[wi].signed {
            s.edit.fm.focus = None;
            crate::signatures::open_field(s, name);
            return;
        }
        // A blur script can change the form. Run it once before the signing
        // dialog records the document revision and check the target again.
        let target = s.edit.fm.focus.take();
        blurred(s, fi);
        if in_view(s, target).is_some()
            && let Some(f) = field(s, fi)
            && f.name == name && f.widgets[wi].annot == annot && f.widgets[wi].signable
        {
            super::sign::certificate::open_field(s, name);
        }
        return;
    }
    let on = f.widgets[wi].on.clone();
    let v = match (&f.kind, &f.value) {
        (Kind::Check, Value::On(Some(_))) => Value::On(None),
        (Kind::Check | Kind::Radio, _) => Value::On(on.clone()),
        (Kind::Combo { .. } | Kind::List { .. }, _) => {
            s.edit.fm.choosing = true;
            return;
        }
        _ => return,
    };
    let radio = (f.kind == Kind::Radio).then_some(on).flatten();
    if f.value == v || crate::js::toggled(s, fi, radio) {
        return;
    }
    set(s, fi, v);
}

fn choose(s: &mut App, fi: usize, n: usize) {
    let Some(f) = field(s, fi) else { return };
    let Some((export, _)) = f.options.get(n) else { return };
    let mut c = match &f.value {
        Value::Choice(c) => c.clone(),
        _ => vec![],
    };
    if matches!(f.kind, Kind::List { multi: true }) {
        if let Some(at) = c.iter().position(|x| x == export) {
            c.remove(at);
        } else {
            c.push(export.clone());
            // In the options' order, as /I lists them.
            c.sort_by_key(|x| f.options.iter().position(|(e, _)| e == x));
        }
    } else {
        c = vec![export.clone()];
    }
    let same = f.value == Value::Choice(c.clone());
    // A choice commits as it's made (the menu closes on it), as CommitOnSelChange asks.
    let picked: Vec<usize> = c.iter().filter_map(|x| f.options.iter().position(|(e, _)| e == x)).collect();
    s.edit.fm.choosing = false;
    if same || crate::js::chosen(s, fi, picked) {
        return;
    }
    set(s, fi, Value::Choice(c));
}

fn set(s: &mut App, fi: usize, v: Value) {
    let Some(f) = field(s, fi) else { return };
    if f.value == v {
        return;
    }
    let r = f.field;
    super::apply(s, Op::SetFields { values: vec![(r, v)] });
}

/// A text field's typing changed its text: its keystroke script, when it has one, takes the change
/// or puts the text back as it was.
fn keystroke(s: &mut App) {
    let Some((fi, _)) = focused(s) else { return };
    // An input method's composition is one keystroke, once it's committed.
    if s.edit.fm.text.is_composing() {
        return;
    }
    let now = s.edit.fm.text.text.clone();
    let before = std::mem::take(&mut s.edit.fm.typed);
    if now == before {
        s.edit.fm.typed = before;
        return;
    }
    s.edit.fm.typed = match crate::js::keystroke(s, fi, &before, &now) {
        Some((true, text)) => {
            if text != now {
                s.edit.fm.text.amend_text(text.clone());
            }
            text
        }
        Some((false, _)) => {
            s.edit.fm.text.amend_text(before.clone());
            before
        }
        None => now,
    };
}

/// Whether a focused text form field has typed text that differs from its committed value.
#[cfg(any(test, feature = "updates"))]
pub(super) fn has_uncommitted(s: &App) -> bool {
    s.edit.fm.focus.is_some_and(|(tab_id, _, _)| has_uncommitted_in(s, tab_id))
}

/// Whether tab `tab_id` has a focused text form field with uncommitted typed text.
#[cfg(any(test, feature = "fs"))]
pub(super) fn has_uncommitted_in(s: &App, tab_id: u64) -> bool {
    let Some((fid, fi, _)) = s.edit.fm.focus else { return false };
    if fid != tab_id {
        return false;
    }
    let Some(tab) = s.tabs.iter().find(|t| t.id == tab_id) else { return false };
    let Some(f) = tab.edit.fields.get(fi) else { return false };
    if !matches!(f.kind, Kind::Text { .. }) {
        return false;
    }
    let mut t = s.edit.fm.text.text.clone();
    if let Some(n) = f.max_len.filter(|n| *n > 0) {
        t = t.chars().take(n).collect();
    }
    f.value != Value::Text(t)
}

/// Write the text being typed to its field (once it differs), through its scripts when they run.
/// False when they refused it: the editor stays, as typed, with the reason under it.
pub fn commit(s: &mut App) -> bool {
    commit_with(s, 0)
}

/// `commit`, `key` saying what committed it (1 a click away, 2 Return, 3 Tab).
fn commit_with(s: &mut App, key: i64) -> bool {
    let Some((fi, _)) = focused(s) else { return true };
    let Some(f) = field(s, fi) else { return true };
    if !matches!(f.kind, Kind::Text { .. }) {
        return true;
    }
    let mut t = s.edit.fm.text.text.clone();
    // A value the document came with can be longer than its MaxLen: written, it's cut.
    if let Some(n) = f.max_len.filter(|n| *n > 0) {
        t = t.chars().take(n).collect();
    }
    if let Some(taken) = crate::js::commit_text(s, fi, &t, key) {
        return taken;
    }
    set(s, fi, Value::Text(t));
    true
}

/// Leave the field being filled: its commit, then its blur. False when its scripts refused the
/// value (it stays, and isn't blurred).
/// Leave the focused field as a click away does, what's typed in it committed: for Undo and Redo,
/// whose toolbar buttons keep the focus where it is. False when its script refuses the value.
pub fn leave_focused(s: &mut App) -> bool {
    if s.edit.fm.focus.is_none() {
        return true;
    }
    if !leave(s, 1) {
        return false;
    }
    s.edit.fm.focus = None;
    true
}

fn leave(s: &mut App, key: i64) -> bool {
    let Some((fi, _)) = focused(s) else { return true };
    if !commit_with(s, key) {
        return false;
    }
    blurred(s, fi);
    true
}

fn blurred(s: &mut App, fi: usize) {
    if let Some(name) = field(s, fi).filter(|f| !f.widgets.iter().any(|w| w.signed)).map(|f| f.name.clone()) {
        crate::js::blurred(s, &name);
    }
}

/// Esc: the typing is dropped (the field keeps its value), and with it a refusal said under it.
pub fn cancel(s: &mut App) {
    if let Some((fi, _)) = focused(s) {
        if let Some(t) = s.tab_mut() {
            t.js.error = None;
        }
        blurred(s, fi);
    }
    s.edit.fm.focus = None;
}

/// Tab or ⇧Tab: the next field in the form's order (wrapping), scrolled into view. From the
/// palette, the one after (or before) the field filled last, else the first (or last).
pub fn step(s: &mut App, forward: bool, tx: &mut Tx) {
    if !leave(s, 3) {
        refocus(s, tx);
        return;
    }
    let Some(tab) = s.tab() else { return };
    let order = forms::tab_order(&tab.edit.fields);
    if order.is_empty() {
        return;
    }
    let at = focused(s).or_else(|| in_view(s, s.edit.fm.last)).and_then(|(fi, wi)| order.iter().position(|o| *o == (fi, wi)).or_else(|| order.iter().position(|o| o.0 == fi)));
    let n = order.len();
    let next = match at {
        Some(i) if forward => (i + 1) % n,
        Some(i) => (i + n - 1) % n,
        None if forward => 0,
        None => n - 1,
    };
    let (fi, wi) = order[next];
    focus(s, fi, wi, Some(tx));
    reveal(s, fi, wi);
}

fn reveal(s: &mut App, fi: usize, wi: usize) {
    let (viewport, scale) = (s.viewport, s.scale);
    let Some(tab) = s.tab_mut() else { return };
    let Some(w) = tab.edit.fields.get(fi).and_then(|f| f.widgets.get(wi)) else { return };
    let (Some(p), r) = (w.page, w.rect) else { return };
    let l = &tab.view.layout;
    if p >= l.len() {
        return;
    }
    let z = l.zoom;
    let (top, bottom) = (l.tops[p] + r[1] as f32 * z, l.tops[p] + r[3] as f32 * z);
    if top < tab.view.scroll[1] || bottom > tab.view.scroll[1] + viewport[1] {
        tab.view.scroll[1] = top - viewport[1] * 0.35;
    }
    let (x0, x1) = (l.lefts[p] + r[0] as f32 * z, l.lefts[p] + r[2] as f32 * z);
    if x0 < tab.view.scroll[0] || x1 > tab.view.scroll[0] + viewport[0] {
        tab.view.scroll[0] = x0 - viewport[0] * 0.1;
    }
    tab.view.apply_scroll(viewport, scale);
    crate::tiles::sync(s);
}

/// Return and Space activate a check box, radio button, choice or signature field.
pub fn on_widget(s: &App) -> bool {
    focused(s).is_some_and(|(fi, wi)| interactive(s, fi, wi) && field(s, fi).is_some_and(|f| !matches!(f.kind, Kind::Text { .. })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    /// A PDF from object bodies, numbered 1 on.
    fn pdf(objs: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    fn action(code: &str) -> String {
        format!("<< /S /JavaScript /JS ({}) >>", code.replace('(', "\\(").replace(')', "\\)"))
    }

    fn app_with(bytes: Vec<u8>) -> App {
        let doc = reader_core::Document::from_bytes(bytes, None).expect("open");
        let sizes = Arc::new(doc.page_sizes_quick(&[]).0);
        let mut app = crate::app::init();
        app.viewport = [600.0, 400.0];
        app.canvas = [600.0, 400.0];
        app.scale = 1.0;
        crate::config::set("scripts", Some(true));
        let mut tab = crate::tab::Tab::new(1, PathBuf::from("test.pdf"));
        tab.doc = Some(doc);
        tab.view.layout = crate::layout::Layout::new(sizes, 1.0, app.viewport, app.scale);
        tab.view.viewport = app.viewport;
        tab.view.placed = true;
        app.tabs = vec![tab];
        app.active = 0;
        let _ = crate::edit::editor_at(&mut app, 0);
        if let Some(ed) = app.tabs[0].edit.editor.as_ref() {
            app.tabs[0].edit.fields = forms::fields(&ed.doc);
        }
        app
    }

    fn value(app: &App, name: &str) -> Option<Value> {
        let ed = app.tabs[0].edit.editor.as_ref()?;
        forms::fields(&ed.doc).into_iter().find(|f| f.name == name).map(|f| f.value)
    }

    /// The pointer over a widget runs its `/AA /E`, and leaving it runs `/AA /X`, once each.
    #[test]
    fn mouse_enter_and_exit_run_the_widgets_scripts() {
        let bytes = pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /DA (/Helv 10 Tf 0 g) >> >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 7 0 R] >>".to_vec(),
            b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
            b"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 150 120 170] /P 3 0 R >>".to_vec(),
            // A split field: its widget (7) carries the mouse actions, not the field (6).
            b"<< /FT /Tx /T (hov) /V () /Kids [7 0 R] >>".to_vec(),
            format!(
                "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /Rect [20 200 120 220] /P 3 0 R /AA << /E {} /X {} >> >>",
                action(r#"this.getField("out").value = "enter";"#),
                action(r#"this.getField("out").value = "exit";"#),
            )
            .into_bytes(),
        ]);
        let mut app = app_with(bytes);
        app.tabs[0].js.present = true;
        assert!(app.tabs[0].edit.fields[1].actions.iter().any(|(k, _)| k == "E"), "the widget's /AA /E reaches the field");
        assert!(app.tabs[0].edit.fields[1].actions.iter().any(|(k, _)| k == "X"), "the widget's /AA /X reaches the field");
        // The widget's own box, at its centre in view space.
        let r = app.tabs[0].edit.fields[1].widgets[0].rect;
        let (cx, cy) = (((r[0] + r[2]) / 2.0) as f32, ((r[1] + r[3]) / 2.0) as f32);
        let (left, top, zoom) = {
            let l = &app.tabs[0].view.layout;
            (l.lefts[0], l.tops[0], l.zoom)
        };
        let (x, y) = (left + cx * zoom, top + cy * zoom);
        assert!(hover(&mut app, x, y), "the pointer entered the widget");
        assert_eq!(value(&app, "out"), Some(Value::Text("enter".into())));
        assert!(!hover(&mut app, x, y), "no change while it stays");
        assert!(hover(&mut app, left + 300.0, top + 350.0), "the pointer left it");
        assert_eq!(value(&app, "out"), Some(Value::Text("exit".into())));
    }

    /// A push button with no script still acts: its `/A` layer switch runs through the same
    /// dispatcher a link uses.
    #[test]
    fn a_push_buttons_layer_action_runs_without_scripts() {
        let bytes = pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] /D << /ON [6 0 R] >> >> /AcroForm << /Fields [4 0 R] >> >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Annots [4 0 R] >>".to_vec(),
            b"<< /FT /Btn /T (layers) /Ff 65536 /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R /MK << /CA (Layers) >> /A << /S /SetOCGState /State [/OFF 6 0 R] >> >>".to_vec(),
            b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
            b"<< /Type /OCG /Name (Layer A) >>".to_vec(),
        ]);
        let mut app = app_with(bytes);
        let doc = app.tabs[0].doc.clone().unwrap();
        let id = reader_core::layers::LayerId::new(6, 0);
        assert!(!doc.layer_snapshot().unwrap().inactive.contains(&id));
        assert!(!crate::js::active(&app), "the document has no scripts");
        let mut tx = Tx::default();
        click_button(&mut app, 0, 0, &mut tx);
        assert!(doc.layer_snapshot().unwrap().inactive.contains(&id), "the layer turned off");
    }

    /// A link's script makes a document that had no scripts take one, and its write lands.
    #[test]
    fn a_links_script_turns_scripts_on() {
        let bytes = pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_vec(),
            b"<< /Length 0 >>\nstream\n\nendstream".to_vec(),
            b"<< /FT /Tx /T (out) /V () /Type /Annot /Subtype /Widget /Rect [20 200 120 220] /P 3 0 R >>".to_vec(),
        ]);
        let mut app = app_with(bytes);
        assert!(!app.tabs[0].js.present);
        let link = reader_core::PageLink {
            rect: [20.0, 200.0, 120.0, 220.0],
            target: LinkTarget::JavaScript(r#"this.getField("out").value = "ran";"#.into()),
            next: Vec::new(),
        };
        let mut tx = Tx::default();
        assert!(crate::nav::follow_link(&mut app, &mut tx, 0, &link));
        assert!(app.tabs[0].js.present);
        assert_eq!(value(&app, "out"), Some(Value::Text("ran".into())));
    }
    /// Regression for desktop-ui tear replay: jumping back to page 0 right after leaving the grid
    /// on page 1 (`GoTo(1) -> PagesPerRow(8) -> PagesPerRow(1) -> Fit(Width) + GoTo(0)`) must not
    /// leave page 0 suppressed by its stale `leaving` flip, so its form field stays live and
    /// clickable immediately.
    fn forms_two_page_pdf() -> Vec<u8> {
        pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) >> >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 600 700] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Annots [5 0 R] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
            b"<< /FT /Tx /T (qty) /V (2) /Type /Annot /Subtype /Widget /Rect [40 560 260 594] /P 3 0 R /F 4 >>".to_vec(),
        ])
    }

    #[test]
    fn returning_to_a_page_after_leaving_the_grid_keeps_its_fields_live() {
        let bytes = forms_two_page_pdf();
        let mut app = app_with(bytes);
        app.viewport = [1164.0, 760.0];
        app.canvas = [1164.0, 760.0];
        app.tabs[0].view.viewport = app.viewport;
        app.fit(crate::tab::Fit::Width);

        // Exact sequence from the shrunk 6-step desktop-ui replay:
        app.go_to_page(1, None);
        crate::arrange::set(&mut app, 8);
        crate::arrange::set(&mut app, 1);
        assert!(app.tabs[0].view.flip(0).is_some_and(|f| f.leaving), "leaving the grid on page 1 marks page 0 as leaving");

        // Jumping back to page 0 immediately invalidates the stale leaving flip.
        app.fit(crate::tab::Fit::Width);
        app.go_to_page(0, None);
        assert!(app.tabs[0].view.flip(0).is_none(), "stale leaving flip must not survive navigation back to page 0");

        let mut rt = rune::Runtime::new(
            app,
            |s, _cx| {
                let k = crate::chrome::kit(false);
                crate::viewer::viewer(s, k, false)
            },
            (1164.0, 760.0),
            rune::Env::new(false, 1.0),
        );
        rt.frame(1.0 / 60.0);
        rt.try_click("form-0-0").expect("form-0-0 must be live and clickable after returning to page 0");
    }

    #[test]
    fn interrupting_a_page_flip_mid_flight_lands_page_at_layout_rect() {
        // Second shrunk desktop-ui replay: switching from 8-per-row grid back to 1-per-row while
        // scrolled starts a live offset+scale flip on page-0 (origin (0, 0), heading toward
        // [0, 0] and 1.0). Interrupting that flip mid-flight with fit + go_to_page(0) via an
        // instant/poll commit drops the live bindings and origin(0, 0); page-0 must land at its
        // full layout rect immediately with no orphaned spring shifting its drawn box off screen.
        let bytes = forms_two_page_pdf();
        let mut app = app_with(bytes);
        app.viewport = [1164.0, 760.0];
        app.canvas = [1164.0, 760.0];
        app.tabs[0].view.viewport = app.viewport;
        app.fit(crate::tab::Fit::Width);

        let mut rt = rune::Runtime::new(
            app,
            |s, _cx| {
                let k = crate::chrome::kit(false);
                crate::viewer::viewer(s, k, false)
            },
            (1164.0, 760.0),
            rune::Env::new(false, 1.0),
        );
        rt.frame(1.0 / 60.0);

        // Enter 8-per-row grid, settle layout, scroll down, then switch back to 1-per-row so
        // page-0 starts a live MOVE flip from the small grid rect while scroll.y > 0.
        rt.update(|s, tx| {
            tx.instant();
            crate::arrange::set(s, 8);
        });
        rt.frame(1.0 / 60.0);
        rt.update(|s, tx| {
            tx.instant();
            s.scroll_by(0.0, 200.0);
            crate::arrange::set(s, 1);
        });
        // Mirror app::settle's poll steps: arm (frame 1), release live springs to rest (frame 2),
        // then advance a frame mid-flight.
        for _ in 0..3 {
            let mut tx = rune::Tx::default();
            crate::app::settle(&mut rt.state, &mut tx);
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.state.tabs[0].view.flip(0).is_some(), "page-0 flip should still be active before jump");
        let mid = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("page-0")).expect("page-0 mid-flight");
        let expected_w = rt.state.tabs[0].view.layout.page_rect(0).width();
        assert!(mid.rect[2] < expected_w - 50.0, "expected page-0 to be mid-flight before jump, got {:?}", mid.rect);

        // Interrupt the mid-flight flip with fit + go_to_page(0) on an instant/poll commit
        // (enabling keep_flights in Rune while unbinding live_offset/live_scale and origin(0, 0)).
        rt.update(|s, tx| {
            tx.instant();
            s.fit(crate::tab::Fit::Width);
            s.go_to_page(0, None);
        });
        let mut tx = rune::Tx::default();
        crate::app::settle(&mut rt.state, &mut tx);
        rt.frame(1.0 / 60.0);

        assert!(rt.state.tabs[0].view.flip(0).is_none(), "jump must invalidate the active flip");
        let expected_w = rt.state.tabs[0].view.layout.page_rect(0).width();
        let page0 = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("page-0")).expect("page-0 after jump");
        assert!(
            (page0.rect[2] - expected_w).abs() < 1.0,
            "page-0 kept a mid-flight scale spring after jump: {:?} vs expected width {expected_w}",
            page0.rect
        );
        assert!(page0.rect[1] < 200.0, "page-0 kept a mid-flight offset spring after jump: {:?}", page0.rect);
    }
}
