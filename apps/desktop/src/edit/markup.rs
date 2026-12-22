//! Marking up, with no mode to turn on: highlight, underline and strike-through on the selected
//! text (recognised text too); notes, text boxes, drawings (pen, rectangles, ellipses, arrows,
//! lines) and
//! redaction areas on the pages; annotations picked with a click at any time, to move, recolour,
//! retext or delete. They're reader-ops' markup annotations (`edit::annots`), standard PDF
//! annotations every reader shows.
//!
//! What concerns a selection appears beside it: selected text gets a strip of what can be done
//! with it, a picked annotation its Colour, Edit text and Delete. Drawing is the one mode (its pill
//! at the foot of the pages, left with Done or Esc); a text mark asked for with nothing selected
//! stays on, marking each selection, until Esc. The tools are commands in the one table
//! (`menu.rs`), so the toolbar, the menus, the palette and the shortcuts all come here.

use reader_i18n::{Msg, msg, t};
use crate::app::App;
use crate::tab::Tab;
use reader_core::Point;
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::{FontSpec, Op, OpResult};
use reader_ops::pdf::Ref;
use rune::shape::Shape as Drawn;
use rune::{Color, Cursor, Drag, El, Icon, LineCap, Phase, TextEdit, Tx, canvas, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Placement, Popover};
use rune_theme_opencode::icons as ic;

/// What the pointer is over with nothing armed: an annotation a drag moves, a picked text box's
/// edge (its width, or its height), a picked drawing's handle, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hover {
    Nothing,
    Movable,
    Edge(Edge),
    Handle(Handle),
}

/// A picked text box's edge a drag moves: its left or right (its width), or, for one whose text
/// fits its rectangle, its foot (its height).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Foot,
}

/// A picked drawing's handles: a rectangle's, an ellipse's or ink's turn, above it; a line's or an arrow's
/// start (0) and end (1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Turn,
    End(usize),
}

/// A handle's radius, and how far above the picked drawing's outline the turn handle sits, in
/// view points.
const HANDLE: f32 = 4.5;
const TURN_GAP: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Nothing armed: a press selects text or picks an annotation.
    #[default]
    Select,
    Highlight,
    Underline,
    StrikeOut,
    /// The next click puts a note there.
    Note,
    /// The next click puts a text box there.
    TextBox,
    Ink,
    Rect,
    Ellipse,
    Arrow,
    Line,
    Redact,
    /// Edit text: changes the page's own text (see `text_edit`).
    Text,
}

impl Tool {
    /// A text mark: marks the selection.
    fn marks(self) -> bool {
        matches!(self, Tool::Highlight | Tool::Underline | Tool::StrikeOut)
    }
    /// Drawing, the one mode.
    pub fn draws(self) -> bool {
        matches!(self, Tool::Ink | Tool::Rect | Tool::Ellipse | Tool::Arrow | Tool::Line)
    }
}

/// The six colours: the theme's light scales, since annotations sit on paper in both modes.
/// Each colour's name (in the current language when asked) and its theme scale.
pub const COLORS: [(Msg, &str); 6] = [(msg::COLOUR_YELLOW, "solaris"), (msg::COLOUR_GREEN, "apple"), (msg::COLOUR_BLUE, "blue"), (msg::COLOUR_PURPLE, "lilac"), (msg::COLOUR_RED, "ember"), (msg::COLOUR_BLACK, "ink")];
const YELLOW: usize = 0;
const BLACK: usize = 5;
/// A rectangle's fills after None (its outline alone): White, to cover what's under it, then the
/// six as its lines take them; `fill` and `fill_name` index them.
pub const FILLS: usize = COLORS.len() + 1;
/// Ink, rectangles, arrows and lines, in points: a new drawing's until another is picked.
const WIDTH: f64 = 2.0;
/// The drawings' widths, in points.
pub const WIDTHS: [f64; 5] = [1.0, 2.0, 3.0, 5.0, 8.0];
/// Highlights are the colour's step 9 at this opacity (as search hits); the rest step 11, opaque.
const HIGHLIGHT_OPACITY: f64 = 0.4;
/// Text boxes' sizes, in points: the size presets, and a new box's until another is picked.
pub const SIZES: [f64; 7] = [8.0, 10.0, 12.0, 14.0, 18.0, 24.0, 36.0];
const BOX_SIZE: f64 = 12.0;
/// How near a picked text box's left or right edge a press takes the edge (its width), in view
/// points.
const EDGE_GRAB: f32 = 5.0;

pub struct State {
    pub tool: Tool,
    /// The text mark the toolbar's Highlight makes (its ▾ picks Underline or Strike-through).
    pub mark: Tool,
    /// The drawing tool Drawing starts with: the last one used.
    pub pen: Tool,
    /// The colours in use (indices into the six): marks, notes and text boxes; and drawings.
    pub color: usize,
    pub ink: usize,
    /// What a new rectangle is filled with (an index into the fills), none for its outline alone.
    pub fill: Option<usize>,
    /// A new drawing's line width (one of `WIDTHS`).
    pub width: f64,
    /// The picked annotation's colours, or the drawing pill's, are showing; and its fills.
    color_open: bool,
    ink_open: bool,
    fill_open: bool,
    /// What's being drawn: its page and its points (page space).
    drawing: Option<(usize, Vec<[f64; 2]>)>,
    /// The picked annotation: its page and object.
    pub picked: Option<(usize, Ref)>,
    /// The picked annotation being dragged: where the press was and how far it has moved.
    moving: Option<([f64; 2], [f64; 2])>,
    /// A picked text box's edge being dragged: which, and the box's rectangle as it goes.
    sizing: Option<(Edge, [f64; 4])>,
    /// A picked drawing's handle being dragged, and the shape as it goes (page space).
    handling: Option<(Handle, Shape)>,
    /// A drawing just turned, reshaped or moved (`apply_drawn`).
    linger: Option<Linger>,
    /// A text box being placed: its page, where the press was, and where the pointer is.
    boxing: Option<(usize, [f64; 2], [f64; 2])>,
    /// The size of a new text box (one of `SIZES`), and the size presets are showing.
    pub size: f64,
    pub font: Option<FontSpec>,
    size_open: bool,
    /// What the pointer is over with nothing armed, for its cursor.
    hover: Hover,
    /// A note or text box was just placed: the rest of its press, to the release, is its own. As
    /// a text selection, its release picked what was under it, nothing after a drag, and let go
    /// of the new one: its editor went unseen and its text was lost (an empty box saved).
    placing: bool,
    /// The picked annotation's text, while its editor is open.
    pub note: TextEdit,
    pub(super) note_open: bool,
    /// The note editor just opened: its field takes the keys on the next poll (`app::poll`).
    pub focus_note: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tool: Tool::Select,
            mark: Tool::Highlight,
            pen: Tool::Ink,
            color: 0,
            ink: BLACK,
            fill: None,
            width: WIDTH,
            color_open: false,
            ink_open: false,
            fill_open: false,
            drawing: None,
            picked: None,
            moving: None,
            sizing: None,
            handling: None,
            linger: None,
            boxing: None,
            size: BOX_SIZE,
            font: None,
            size_open: false,
            hover: Hover::Nothing,
            placing: false,
            note: TextEdit::default(),
            note_open: false,
            focus_note: false,
        }
    }
}

/// A drawing just turned, reshaped or moved, drawn as it now is over the page drawn without it
/// where it was, until the page is drawn anew: the old tiles showed it where it was meanwhile,
/// for a frame or more (about half a second in a debug build), after its preview had gone.
struct Linger {
    tab: u64,
    page: usize,
    /// The document the edit made (another edit, or an undo, ends it).
    doc: u64,
    layers: u64,
    z: f32,
    theme: reader_core::PageTheme,
    markup: Markup,
    under: Option<std::rc::Rc<super::text_box::Under>>,
}

/// Colour `i`: a highlight's at the scale's step 9; ink, shapes and stamps a step darker (11),
/// to read as lines on paper, except Yellow, whose 11 is olive: it's the highlight's yellow too,
/// so a colour is one colour whatever draws with it; and Black, whose 11 is a mid grey: its ink
/// is the scale's darkest, 12, as a signature's (`sign::ink_color`).
pub fn color(i: usize, highlight: bool) -> Color {
    let i = i % COLORS.len();
    let step = if highlight || i == YELLOW { 9 } else if i == BLACK { 12 } else { 11 };
    rune_theme_opencode::scale(COLORS[i].1, false, step)
}

fn rgb(c: Color) -> [f64; 3] {
    [c.r as f64, c.g as f64, c.b as f64]
}

/// Fill `i`: White, then the six in their lines' step, so a colour is one colour inside and out.
pub fn fill(i: usize) -> Color {
    if i == 0 { Color::WHITE } else { color(i - 1, false) }
}

/// What a mark in `c` shows once written: `rgb` gives the file `c`'s linear components, which
/// a reader takes as sRGB; so the shape being drawn shows what letting go leaves, no change of
/// colour at the release.
fn as_written(c: Color, theme: reader_core::PageTheme) -> Color {
    if theme == reader_core::PageTheme::Night {
        let rgba = [c.r, c.g, c.b, c.a].map(|v| (v * 255.0).round() as u8);
        return reader_view_core::tiles::solid_color(Some(theme.ink(rgba, false)));
    }
    let [r, g, b] = [c.r, c.g, c.b].map(rune::color::srgb_decode);
    Color { r, g, b, a: c.a }
}

pub fn fill_name(i: usize) -> &'static str {
    if i == 0 { t::colour_white() } else { COLORS[(i - 1) % COLORS.len()].0.text() }
}

pub use reader_view_core::icons::HIGHLIGHT;
pub use reader_view_core::icons::UNDERLINE;
pub use reader_view_core::icons::STRIKE;
pub use reader_view_core::icons::INK;
static LINE: Icon = Icon { name: "markup-line", view: 16.0, body: r#"<path d="M3.5 12.5L12.5 3.5" stroke="currentColor" stroke-linecap="round"/>"# };
/// Width: three strokes, thin to thick.
static WIDTH_ICON: Icon = Icon { name: "markup-width", view: 16.0, body: r#"<path d="M2.5 3.5H13.5" stroke="currentColor" stroke-width="0.75"/><path d="M2.5 7.5H13.5" stroke="currentColor" stroke-width="1.5"/><path d="M2.5 12H13.5" stroke="currentColor" stroke-width="3"/>"# };
static ELLIPSE: Icon = Icon { name: "markup-ellipse", view: 16.0, body: r#"<ellipse cx="8" cy="8" rx="5.5" ry="4.5" stroke="currentColor"/>"# };
static RECT: Icon = Icon { name: "markup-rect", view: 16.0, body: r#"<rect x="2.5" y="3.5" width="11" height="9" rx="0.5" stroke="currentColor"/>"# };
pub use reader_view_core::icons::REDACT;
pub use reader_view_core::icons::UNDO;


// ---- Commands ----

/// The tool's command (the toolbar, Edit ▸ Mark up, the palette, its shortcut): with text
/// selected a text tool acts on it at once; otherwise the tool is armed, or put down if it was.
pub fn command(s: &mut App, tool: Tool) {
    let selected = s.tab().and_then(|t| t.view.selection).is_some_and(|sel| !sel.is_empty());
    if selected {
        match tool {
            Tool::Highlight | Tool::Underline | Tool::StrikeOut => return mark_selection(s, tool),
            Tool::Note => return note_selection(s),
            Tool::Redact => return redact_selection(s),
            Tool::Text => return edit_selection(s),
            _ => {}
        }
    }
    let tool = if tool == Tool::Ink { s.edit.mk.pen } else { tool };
    let same = s.edit.mk.tool == tool || (tool.draws() && s.edit.mk.tool.draws());
    set_tool(s, if same { Tool::Select } else { tool });
}

/// Arms `t` (Select puts the tool down): what was picked, typed or open goes with the last one.
pub fn set_tool(s: &mut App, t: Tool) {
    close_note(s);
    super::text_edit::commit(s);
    super::text_box::commit(s);
    s.edit.te.note = None;
    super::sign::reset(s);
    super::stamping::reset(s);
    s.edit.mk.tool = t;
    s.edit.mk.picked = None;
    s.edit.mk.handling = None;
    (s.edit.mk.color_open, s.edit.mk.ink_open, s.edit.mk.fill_open, s.edit.mk.size_open) = (false, false, false, false);
    if t.draws() {
        s.edit.mk.pen = t;
    }
    // Picking reads the annotations through the editor (opening it changes nothing).
    if t != Tool::Select {
        let _ = super::editor(s);
    }
    if t == Tool::Text {
        super::text_edit::started(s);
    }
}

/// Whether a press on the pages goes to a tool (armed, or a signature or stamp waiting to be
/// placed) rather than to links and form fields.
pub fn busy(s: &App) -> bool {
    !(s.edit.mk.tool == Tool::Select || s.edit.mk.tool.marks()) || super::sign::placing(s) || super::stamping::placing(s)
}

// ---- Acting ----

fn markup(s: &App, shape: Shape) -> Markup {
    // Drawings, and text boxes (typed as a pen would write), take the drawing colour.
    let lines = matches!(shape, Shape::Ink(_) | Shape::Square(_) | Shape::Circle(_) | Shape::Arrow(..) | Shape::Line { .. });
    let i = if lines || matches!(shape, Shape::FreeText { .. }) { s.edit.mk.ink } else { s.edit.mk.color };
    let mut m = mark(shape, i);
    if lines {
        m.width = s.edit.mk.width;
    }
    if filled(&m.shape) {
        m.fill_color = s.edit.mk.fill.map(|f| rgb(fill(f)));
    }
    m
}

/// A new text box's colour: the drawing colour (`markup`).
pub(super) fn text_box_color(s: &App) -> [f64; 3] {
    rgb(color(s.edit.mk.ink, false))
}

/// The colours' English names, as agents give them (`agents::live`), in [`COLORS`]' order.
#[cfg(feature = "agents")]
pub(crate) const COLOR_NAMES: [&str; 6] = ["yellow", "green", "blue", "purple", "red", "black"];

/// A mark in colour `i`, as the markup tools make it (an agent's look the same as the person's).
pub(crate) fn mark(shape: Shape, i: usize) -> Markup {
    let highlight = matches!(shape, Shape::Highlight(_));
    // A note is a filled icon: the lighter step, like a highlight but opaque.
    let c = rgb(color(i, highlight || matches!(shape, Shape::Note(_))));
    let opacity = if highlight { HIGHLIGHT_OPACITY } else { 1.0 };
    Markup { shape, color: c, opacity, width: WIDTH, contents: None, ..Markup::default() }
}

fn add(s: &mut App, page: usize, m: Markup) -> Option<Ref> {
    let (id, date) = annots::stamp();
    match super::apply(s, Op::AddMarkup { page, markup: m, id, date }) {
        Some(OpResult::Annot(r)) => Some(r),
        _ => None,
    }
}

/// The selected text's line rectangles (page space), by page.
fn selection_rects(s: &App) -> Vec<(usize, Vec<[f64; 4]>)> {
    let Some(tab) = s.tab() else { return vec![] };
    let (Some(doc), Some(sel)) = (tab.doc.as_ref(), tab.view.selection) else { return vec![] };
    if sel.is_empty() {
        return vec![];
    }
    let (a, b) = sel.range();
    let mut out = Vec::new();
    for p in a.page..=b.page.min(doc.page_count().saturating_sub(1)) {
        let Ok(tp) = doc.text_page(p) else { continue };
        if let Some(r) = sel.page_range(p, tp.chars.len()) {
            let rects: Vec<[f64; 4]> = tp.range_rects(r).iter().filter(|r| r.width() > 0.5).map(|r| [r.x0 as f64, r.y0 as f64, r.x1 as f64, r.y1 as f64]).collect();
            if !rects.is_empty() {
                out.push((p, rects));
            }
        }
    }
    out
}

fn clear_selection(s: &mut App) {
    if let Some(t) = s.tab_mut() {
        t.view.selection = None;
    }
}

/// The selected text, highlighted, underlined or struck through: one annotation per page, one
/// rectangle per line.
fn mark_selection(s: &mut App, tool: Tool) {
    for (p, rects) in selection_rects(s) {
        let shape = match tool {
            Tool::Underline => Shape::Underline(rects),
            Tool::StrikeOut => Shape::StrikeOut(rects),
            _ => Shape::Highlight(rects),
        };
        let m = markup(s, shape);
        add(s, p, m);
    }
    clear_selection(s);
}

/// Add note, with text selected: one highlight that carries the note (as Preview and Edge make
/// it), its bubble open for the words; a selection over pages, one highlight a page,
/// the first carrying it.
fn note_selection(s: &mut App) {
    let mut first = None;
    for (p, rects) in selection_rects(s) {
        let m = markup(s, Shape::Highlight(rects));
        let r = add(s, p, m);
        first = first.or(r.map(|r| (p, r)));
    }
    clear_selection(s);
    if first.is_some() {
        s.edit.mk.picked = first;
        open_note(s);
    }
}

/// Redact, with text selected: its lines marked for redaction.
fn redact_selection(s: &mut App) {
    for (p, rects) in selection_rects(s) {
        for r in rects {
            super::redact::add(s, p, [r[0] - 0.5, r[1] - 0.5, r[2] + 0.5, r[3] + 0.5]);
        }
    }
    clear_selection(s);
}

/// Edit text, with text selected: its first line opens for typing.
fn edit_selection(s: &mut App) {
    let Some((page, rects)) = selection_rects(s).into_iter().next() else { return };
    let r = rects[0];
    set_tool(s, Tool::Text);
    clear_selection(s);
    super::text_edit::press(s, page, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], false);
}

/// Edit text at page point `pt` of `page` (the page's right-click menu): the tool on, and the
/// paragraph or line there opened.
pub fn edit_text_at(s: &mut App, page: usize, pt: [f64; 2]) {
    if s.edit.mk.tool != Tool::Text {
        set_tool(s, Tool::Text);
    }
    super::text_edit::press(s, page, pt, false);
}

/// After the text selection's drag (the viewer's): a text mark that's on marks what was selected.
pub fn after_select(s: &mut App, phase: Phase) {
    if phase == Phase::Up && s.edit.mk.tool.marks() {
        let tool = s.edit.mk.tool;
        mark_selection(s, tool);
    }
}

pub(super) fn picked_annot(s: &App) -> Option<(usize, annots::PageAnnot)> {
    let (page, r) = s.edit.mk.picked?;
    let ed = s.tab()?.edit.editor.as_ref()?;
    annots::list(&ed.doc, page).ok()?.into_iter().find(|a| a.annot == r).map(|a| (page, a))
}

/// A colour from the strip's swatches: the picked annotation takes it, or the selected text is
/// highlighted in it.
fn pick_color(s: &mut App, i: usize) {
    s.edit.mk.color = i;
    s.edit.mk.color_open = false;
    if super::text_box::restyle(s, None, Some(rgb(color(i, false))), None) {
        s.edit.mk.ink = i;
        return;
    }
    if let Some((page, a)) = picked_annot(s)
        && let Some(mut m) = a.markup
    {
        if matches!(m.shape, Shape::FreeText { .. }) {
            s.edit.mk.ink = i;
        }
        m.color = rgb(color(i, matches!(m.shape, Shape::Highlight(_) | Shape::Note(_))));
        super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: m, date: annots::stamp().1 });
    } else if s.tab().and_then(|t| t.view.selection).is_some_and(|sel| !sel.is_empty()) {
        mark_selection(s, Tool::Highlight);
    }
}

/// A fill from Draw's pill or a picked rectangle's menu (none: its outline alone): the picked
/// rectangle takes it, in one edit, and new ones after it.
fn pick_fill(s: &mut App, f: Option<usize>) {
    (s.edit.mk.fill, s.edit.mk.fill_open) = (f, false);
    if let Some((page, a)) = picked_annot(s)
        && let Some(m) = a.markup
        && filled(&m.shape)
    {
        let fill_color = f.map(|i| rgb(fill(i)));
        if fill_color != m.fill_color {
            super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: Markup { fill_color, ..m }, date: annots::stamp().1 });
        }
    }
}

/// A drawing's width (the toolbar's Width or a picked drawing's menu): the picked drawing takes
/// it, and new ones after it.
pub fn pick_width(s: &mut App, w: f64) {
    s.edit.mk.width = w;
    if let Some((page, a)) = picked_annot(s)
        && let Some(m) = a.markup
        && draws_lines(&m.shape)
        && m.width != w
    {
        super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: Markup { width: w, ..m }, date: annots::stamp().1 });
    }
}

/// A drawing with an inside to fill: a rectangle, one turned (a polygon), an ellipse.
fn filled(shape: &Shape) -> bool {
    matches!(shape, Shape::Square(_) | Shape::Polygon(_) | Shape::Circle(_))
}

/// A drawing whose lines have a width to pick.
fn draws_lines(shape: &Shape) -> bool {
    matches!(shape, Shape::Ink(_) | Shape::PressureInk(_) | Shape::Square(_) | Shape::Circle(_) | Shape::Arrow(..) | Shape::Line { .. } | Shape::Polygon(_) | Shape::PolyLine(_))
}

/// The width presets as menu rows, `now`'s checked.
fn width_rows(now: f64) -> Vec<crate::own_menu::Row> {
    use crate::own_menu::{Item, Row};
    WIDTHS.iter().map(|w| Row::Item(Item::new(format!("width-{w}"), format!("{w} pt")).checked((w - now).abs() < 0.01))).collect()
}

/// The toolbar's Width, beside Page Layout while drawing: new drawings' width.
pub fn width_button(s: &App, k: &Kit) -> Option<El> {
    if !s.edit.mk.tool.draws() {
        return None;
    }
    let b = IconButton::new(&WIDTH_ICON).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).help(t::markup_line_width()).expanded(crate::own_menu::open_under(s, "draw-width"));
    Some(b.on_press(|s: &mut App| {
        let rows = width_rows(s.edit.mk.width);
        crate::own_menu::open(s, t::markup_line_width(), rows, crate::own_menu::At::Under("draw-width".into()), |s, picked, _| {
            if let Some(w) = picked.strip_prefix("width-").and_then(|w| w.parse().ok()) {
                s.edit.mk.width = w;
            }
        });
    })
    .build(k)
    .key("draw-width")
    .preserve_focus_on_press(true))
}

/// Shift held while drawing: a line or arrow from `a` turned to the nearest 45°, its length kept;
/// a rectangle or an ellipse made a square or a circle, as wide as the drag's longer side, toward
/// the pointer.
fn snapped(tool: Tool, a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    match tool {
        Tool::Arrow | Tool::Line => {
            let step = std::f64::consts::FRAC_PI_4;
            let angle = (dy.atan2(dx) / step).round() * step;
            let len = dx.hypot(dy);
            [a[0] + len * angle.cos(), a[1] + len * angle.sin()]
        }
        Tool::Rect | Tool::Ellipse => {
            let side = dx.abs().max(dy.abs());
            [a[0] + side.copysign(dx), a[1] + side.copysign(dy)]
        }
        _ => b,
    }
}

/// The fill a picked rectangle shows (as near as the fills go), else new rectangles'.
fn current_fill(s: &App) -> Option<usize> {
    let Some(m) = picked_annot(s).and_then(|(_, a)| a.markup).filter(|m| filled(&m.shape)) else { return s.edit.mk.fill };
    let now = m.fill_color?;
    let near = |i: usize| {
        let c = rgb(fill(i));
        (0..3).map(|j| (c[j] - now[j]).abs()).sum::<f64>()
    };
    (0..FILLS).min_by(|a, b| near(*a).total_cmp(&near(*b)))
}

fn delete_picked(s: &mut App) {
    s.edit.mk.note_open = false;
    s.edit.mk.handling = None;
    s.edit.nt.hover = None;
    if let Some((page, r)) = s.edit.mk.picked.take() {
        super::apply(s, Op::DeleteAnnots { items: vec![(page, r)] });
    }
}

/// Discard any open note bubble without saving (e.g. when reloading the document from disk).
pub(super) fn discard_note(s: &mut App) {
    s.edit.mk.note_open = false;
    s.edit.mk.picked = None;
    s.edit.mk.handling = None;
    s.edit.mk.linger = None;
}

pub(crate) fn dragging(s: &App) -> bool {
    let mk = &s.edit.mk;
    mk.drawing.is_some() || mk.moving.is_some() || mk.sizing.is_some() || mk.boxing.is_some()
}

/// A drag on the pages scrolls them at their edge (`viewer::edge_scroll`): not while a drawing or a
/// stamp is turned by its handle, which follows the pointer's angle about its middle.
pub fn edge_scrolls(s: &App) -> bool {
    !matches!(s.edit.mk.handling, Some((Handle::Turn, _))) && !super::stamping::turning(s)
}

/// Whether an open note bubble has typed text that differs from its saved contents.
#[cfg(any(test, feature = "fs"))]
pub(super) fn has_uncommitted(s: &App) -> bool {
    if !s.edit.mk.note_open {
        return false;
    }
    let text = s.edit.mk.note.text.trim();
    picked_annot(s).and_then(|(_, a)| a.markup).is_some_and(|m| m.contents.as_deref().unwrap_or("") != text)
}

/// Whether tab `tab_id` has an open note bubble with uncommitted changes.
#[cfg(any(test, feature = "fs"))]
pub(super) fn has_uncommitted_in(s: &App, tab_id: u64) -> bool {
    s.tab().is_some_and(|t| t.id == tab_id) && has_uncommitted(s)
}

/// Close the note editor, keeping its text if it changed.
pub(super) fn close_note(s: &mut App) {
    if !std::mem::take(&mut s.edit.mk.note_open) {
        return;
    }
    let text = s.edit.mk.note.text.trim().to_string();
    let Some((page, a)) = picked_annot(s) else { return };
    let Some(mut m) = a.markup else { return };
    if m.contents.as_deref().unwrap_or("") == text {
        return;
    }
    m.contents = (!text.is_empty()).then_some(text);
    super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: m, date: annots::stamp().1 });
}

/// The picked note's bubble, its words ready to type into (a new note, Edit text).
fn open_note(s: &mut App) {
    open_bubble(s, true);
}

/// The picked note's bubble: its words, edited in place, its colour and Delete (`layers`). A
/// click to read it doesn't take the keys (`focus` false) until the words are clicked.
fn open_bubble(s: &mut App, focus: bool) {
    s.edit.mk.color_open = false;
    let text = picked_annot(s).and_then(|(_, a)| a.markup.and_then(|m| m.contents)).unwrap_or_default();
    s.edit.mk.note = TextEdit::new(text);
    (s.edit.mk.note_open, s.edit.mk.focus_note) = (true, focus);
}

/// The picked annotation is a note, or a markup with words: a click opens its bubble rather
/// than the strip.
fn has_bubble(s: &App) -> bool {
    picked_annot(s).and_then(|(_, a)| a.markup).is_some_and(|m| matches!(m.shape, Shape::Note(_)) || (m.contents.is_some() && !matches!(m.shape, Shape::FreeText { .. })))
}

/// The picked note's or comment's bubble, its words taking the keys (its marker was clicked,
/// or pressed from the keyboard).
pub fn open_picked_bubble(s: &mut App) {
    open_bubble(s, true);
}

/// A note's bubble is open.
pub fn bubble_open(s: &App) -> bool {
    s.edit.mk.note_open
}

/// The bubble closed by a press outside it (or Esc, or Done), its words kept. A press on another
/// note's marker opens that one: one click, as with no bubble up (it only closed this one).
fn close_from(s: &mut App, tx: &mut Tx) {
    let was = super::notes::picked(s);
    close_note(s);
    if let Some(p) = tx.press_point() {
        super::notes::press_at(s, p.window_x, p.window_y, was);
    }
}

/// The bubble closed, its words kept.
pub fn close_bubble(s: &mut App) {
    close_note(s);
}

/// How far the picked annotation has been dragged (page space), while it is.
pub fn moving(s: &App) -> Option<[f64; 2]> {
    s.edit.mk.moving.map(|(_, o)| o)
}

/// The picked note dragged by its marker, which takes its own press (a focusable button):
/// `off` its travel in page space. Let go after a drag it moves; after a click its bubble
/// opens, its words taking the keys.
pub fn note_drag(s: &mut App, phase: Phase, off: [f64; 2]) {
    match phase {
        Phase::Down => {
            s.edit.mk.color_open = false;
            s.edit.mk.moving = Some(([0.0, 0.0], [0.0, 0.0]));
        }
        Phase::Move => {
            if let Some((from, _)) = s.edit.mk.moving {
                s.edit.mk.moving = Some((from, off));
            }
        }
        Phase::Up => {
            let Some((_, off)) = s.edit.mk.moving.take() else { return };
            let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
            // A drag's distance on screen, not a click's jitter (`sign::DRAG`).
            let moved = off[0].hypot(off[1]) * z as f64 >= super::sign::DRAG;
            if moved
                && let Some((page, a)) = picked_annot(s)
                && let Some(m) = a.markup
                && let Some(shape) = m.shape.shifted(off)
            {
                super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: Markup { shape, ..m }, date: annots::stamp().1 });
            } else if !moved {
                open_bubble(s, true);
            }
        }
    }
}

/// A note put down on `page`: picked, its editor open.
fn place(s: &mut App, page: usize, m: Markup) {
    if let Some(r) = add(s, page, m) {
        s.edit.mk.picked = Some((page, r));
        open_note(s);
    }
}

/// A note with its icon's top left at `at` (page space).
fn place_note(s: &mut App, page: usize, at: [f64; 2]) {
    let m = markup(s, Shape::Note(at));
    place(s, page, m);
}

/// The annotation under a page point, topmost first, from the shown document's own listing:
/// microseconds, no editor (`Document::annot_at`).
/// A note's marker first: it's drawn at one size at any zoom, not over its rectangle.
pub(super) fn hit(s: &App, page: usize, pt: [f64; 2]) -> Option<reader_core::outline::PageAnnot> {
    hit_in(s.tab()?, page, pt)
}

/// `hit` for a tab alone (the image picking's press, which has the tab in hand).
pub(super) fn hit_in(tab: &Tab, page: usize, pt: [f64; 2]) -> Option<reader_core::outline::PageAnnot> {
    let doc = tab.doc.as_ref()?;
    super::notes::under(doc, page, pt, tab.view.layout.zoom).or_else(|| doc.annot_at(page, [pt[0] as f32, pt[1] as f32]))
}

/// The annotation under a page point as the editor's object: the editor is opened for it, as
/// something is there to move, recolour or delete.
fn pick(s: &mut App, page: usize, pt: [f64; 2]) -> Option<Ref> {
    let a = hit(s, page, pt)?;
    annots::at(&super::editor(s)?.doc, page, a.index)
}

/// A click on the pages that selected nothing (the viewer's): an annotation there is picked, so
/// a text mark (which a press leaves to the text selection) is picked by a click. True when one was.
pub fn click(s: &mut App, page: usize, pt: [f64; 2]) -> bool {
    if s.edit.mk.tool != Tool::Select {
        return false;
    }
    let found = pick(s, page, pt);
    s.edit.mk.picked = found.map(|r| (page, r));
    // Only picked: its comment opens from its marker (or Edit text), not over the lines below
    // when the words were clicked to place the caret or select there.
    found.is_some()
}

fn page_point(s: &App, page: usize, d: &Drag) -> Option<[f64; 2]> {
    let tab = s.tab()?;
    let l = &tab.view.layout;
    let sz = l.sizes.get(page)?;
    let x = ((tab.view.scroll[0] + d.x - l.lefts[page]) / l.zoom).clamp(0.0, sz.w);
    let y = ((tab.view.scroll[1] + d.y - l.tops[page]) / l.zoom).clamp(0.0, sz.h);
    Some([x as f64, y as f64])
}

/// The viewer's drag: drawing, placing notes and text boxes, picking and moving annotations.
/// False leaves it to the text selection (the text marks, and a press off anything movable).
pub fn on_drag(s: &mut App, d: &mut Drag, alt: bool, shift: bool) -> bool {
    let Some(tab) = s.tab() else {
        if d.phase == Phase::Up {
            s.edit.mk.handling = None;
        }
        return false;
    };
    if tab.doc.is_none() || tab.view.layout.is_empty() || tab.view.pinch != 1.0 || tab.view.layout.arrange.grid() {
        if d.phase == Phase::Up {
            s.edit.mk.handling = None;
        }
        return false;
    }
    // The editor opens for a tool, or a press on an annotation (found in the shown document's
    // listing, `hit`): opening it reads the file again, 17–49 ms on a 756- to 1,310-page document,
    // which a press that only selects text shouldn't pay. A save closes it.
    let under = tab.view.layout.to_page(Point::new(tab.view.scroll[0] + d.x, tab.view.scroll[1] + d.y)).0;
    if d.phase == Phase::Down && tab.edit.editor.is_none() {
        if !busy(s) && page_point(s, under, d).and_then(|pt| hit(s, under, pt)).is_none() {
            return false;
        }
        if super::editor(s).is_none() {
            return false;
        }
    }
    // The rest of the press that placed a note or text box (`State::placing`).
    if std::mem::take(&mut s.edit.mk.placing) && d.phase != Phase::Down {
        s.edit.mk.placing = d.phase == Phase::Move;
        return true;
    }
    let page = match (d.phase, &s.edit.mk.drawing, s.edit.mk.picked) {
        (Phase::Down, _, _) => under,
        (_, Some((p, _)), _) => *p,
        (_, None, Some((p, _))) => p,
        _ => under,
    };
    let Some(pt) = page_point(s, page, d) else { return false };
    if super::stamping::on_drag(s, page, pt, d) || super::sign::on_drag(s, page, pt, d) || super::picture::on_drag(s, page, pt, d) {
        return true;
    }
    let tool = s.edit.mk.tool;
    match tool {
        Tool::Highlight | Tool::Underline | Tool::StrikeOut => false,
        Tool::Text => {
            if d.phase == Phase::Down {
                super::text_edit::press(s, page, pt, alt);
            }
            true
        }
        Tool::Select => match d.phase {
            Phase::Down => {
                s.edit.mk.handling = None;
                close_note(s);
                super::text_box::commit(s);
                (s.edit.mk.color_open, s.edit.mk.size_open) = (false, false);
                // A double-click on a text box types in it, the caret where it was pressed (at an
                // edge too: the first press of it took the edge).
                let hit = pick(s, page, pt).or(s.edit.mk.picked.filter(|_| d.clicks >= 2 && text_box_edge(s, page, pt).is_some()).map(|p| p.1));
                if d.clicks >= 2
                    && let Some(r) = hit
                    && super::text_box::edit(s, page, r, Some(pt))
                {
                    s.edit.mk.sizing = None;
                    return true;
                }
                // A picked drawing's handle: it turns, or a line's end moves.
                if let Some(h) = handle_at(s, page, pt)
                    && let Some(m) = picked_annot(s).and_then(|(_, a)| a.markup)
                {
                    s.edit.mk.handling = Some((h, m.shape));
                    return true;
                }
                // A picked text box's left or right edge: its width.
                if let Some((p, r, side)) = text_box_edge(s, page, pt) {
                    s.edit.mk.picked = Some((p, r.0));
                    s.edit.mk.sizing = Some((side, r.1));
                    return true;
                }
                s.edit.mk.picked = hit.map(|r| (page, r));
                // What can move is grabbed; a text mark is left to the selection, and a click
                // picks it (`click`).
                let movable = picked_annot(s).is_some_and(|(_, a)| a.markup.is_none_or(|m| m.shape.shifted([0.0, 0.0]).is_some()));
                if movable {
                    s.edit.mk.moving = Some((pt, [0.0, 0.0]));
                } else {
                    s.edit.mk.picked = None;
                }
                movable
            }
            Phase::Move if s.edit.mk.handling.is_some() => {
                let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
                if let (Some((h, _)), Some((_, a))) = (s.edit.mk.handling.as_ref(), picked_annot(s))
                    && let Some(m) = a.markup.as_ref()
                    && let Some(to) = handled(&a, &m.shape, *h, pt, shift, turn_below(a.rect, z))
                {
                    s.edit.mk.handling = Some((*h, to));
                }
                true
            }
            Phase::Up if s.edit.mk.handling.is_some() => {
                let shape = s.edit.mk.handling.take().map(|(_, shape)| shape);
                if !d.cancelled()
                    && let (Some(shape), Some((page, a))) = (shape, picked_annot(s))
                    && let Some(m) = a.markup.clone()
                    && shape != m.shape
                {
                    apply_drawn(s, page, &a, Markup { shape, ..m });
                }
                true
            }
            Phase::Move if s.edit.mk.sizing.is_some() => {
                if let (Some((side, r)), Some((_, a))) = (s.edit.mk.sizing, picked_annot(s)) {
                    // Room for a character across; a line of the least size its text fits at down.
                    let min = a.markup.as_ref().map_or(12.0, |m| if let Shape::FreeText { size, .. } = m.shape { size * 2.0 } else { 12.0 });
                    let r = match side {
                        Edge::Right => [r[0], r[1], pt[0].max(r[0] + min), r[3]],
                        Edge::Left => [pt[0].min(r[2] - min), r[1], r[2], r[3]],
                        Edge::Foot => [r[0], r[1], r[2], pt[1].max(r[1] + annots::FIT_MIN * 1.2 + 4.0)],
                    };
                    s.edit.mk.sizing = Some((side, r));
                }
                true
            }
            Phase::Move => match s.edit.mk.moving {
                Some((from, off)) => {
                    // A click's jitter isn't a move (it moved the box a little and hid its strip
                    // until the release): none until the press goes a drag's distance on screen
                    // (`sign::DRAG`), then it follows.
                    let to = [pt[0] - from[0], pt[1] - from[1]];
                    let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
                    if off != [0.0, 0.0] || to[0].hypot(to[1]) * z as f64 >= super::sign::DRAG {
                        s.edit.mk.moving = Some((from, to));
                    }
                    true
                }
                None => false,
            },
            Phase::Up if s.edit.mk.sizing.is_some() => {
                // The text wraps at the new width; the box is as tall as its lines then, or, one
                // whose text fits it, as it was made, its text set to fit it again.
                if let (Some((_, r)), Some((page, a))) = (s.edit.mk.sizing.take(), picked_annot(s))
                    && let Some(mut m) = a.markup.clone()
                    && let Shape::FreeText { rect, .. } = &mut m.shape
                    && r != *rect
                {
                    *rect = r;
                    reflow_box(s, page, &a, m);
                }
                true
            }
            Phase::Up => match s.edit.mk.moving.take() {
                Some((_, off)) => {
                    // Moved a drag's distance on screen, not a click's jitter (`Phase::Move`).
                    if off != [0.0, 0.0]
                        && let Some((page, a)) = picked_annot(s)
                        && let Some(m) = a.markup.clone()
                        && let Some(shape) = m.shape.shifted(off)
                    {
                        let to = Markup { shape, ..m };
                        if previewable(&to) {
                            apply_drawn(s, page, &a, to);
                        } else {
                            super::text_box::apply_moved(s, page, &a, &to.clone(), Op::EditMarkup { page, annot: a.annot, markup: to, date: annots::stamp().1 });
                        }
                    } else if off == [0.0, 0.0] && has_bubble(s) {
                        // A click on a note's marker: its words, at once, taking the keys.
                        open_bubble(s, true);
                    }
                    true
                }
                None => false,
            },
        },
        Tool::Note => {
            if d.phase == Phase::Down {
                close_note(s);
                s.edit.mk.tool = Tool::Select;
                let h = annots::NOTE / 2.0;
                place_note(s, page, [pt[0] - h, pt[1] - h]);
                s.edit.mk.placing = true;
            }
            true
        }
        // A click puts the caret there, the box growing as it's typed in; a drag across sets the
        // width its text wraps at, and across and down a box of that size its text fits (its
        // outline follows the drag, `overlay`). Typed in place either way (`text_box`).
        Tool::TextBox => {
            match d.phase {
                Phase::Down => {
                    close_note(s);
                    super::text_box::commit(s);
                    s.edit.mk.boxing = Some((page, pt, pt));
                }
                Phase::Move => {
                    if let Some((p, from, _)) = s.edit.mk.boxing
                        && let Some(at) = page_point(s, p, d)
                    {
                        s.edit.mk.boxing = Some((p, from, at));
                    }
                }
                Phase::Up => {
                    // A drag cancelled places nothing; the tool stays on.
                    if let Some((p, from, to)) = s.edit.mk.boxing.take().filter(|_| !d.cancelled()) {
                        s.edit.mk.tool = Tool::Select;
                        let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
                        super::text_box::place(s, p, from, super::text_box::dragged(from, to, s.edit.mk.size, z));
                    }
                }
            }
            true
        }
        Tool::Ink | Tool::Rect | Tool::Ellipse | Tool::Arrow | Tool::Line | Tool::Redact => {
            match d.phase {
                Phase::Down => {
                    close_note(s);
                    s.edit.mk.picked = None;
                    (s.edit.mk.ink_open, s.edit.mk.fill_open) = (false, false);
                    s.edit.mk.drawing = Some((page, vec![pt]));
                }
                Phase::Move => {
                    if let Some((_, pts)) = &mut s.edit.mk.drawing {
                        match tool {
                            // A point at least half a point from the last one.
                            Tool::Ink => {
                                if pts.last().is_none_or(|l| (l[0] - pt[0]).abs() + (l[1] - pt[1]).abs() > 0.5) {
                                    pts.push(pt);
                                }
                            }
                            _ => {
                                pts.truncate(1);
                                pts.push(if shift { snapped(tool, pts[0], pt) } else { pt });
                            }
                        }
                    }
                }
                Phase::Up => {
                    if let Some((page, pts)) = s.edit.mk.drawing.take() {
                        let (a, b) = (pts[0], *pts.last().unwrap_or(&pts[0]));
                        let size = (b[0] - a[0]).abs().max((b[1] - a[1]).abs());
                        let r = [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
                        if tool == Tool::Redact {
                            // A drag marks an area; a click on a mark takes it away.
                            if size > 2.0 {
                                super::redact::add(s, page, r);
                            } else {
                                super::redact::remove_at(s, page, a);
                            }
                            return true;
                        }
                        let shape = match tool {
                            Tool::Ink => Some(Shape::Ink(vec![pts])),
                            Tool::Rect if size > 2.0 => Some(Shape::Square(r)),
                            Tool::Ellipse if size > 2.0 && r[2] > r[0] && r[3] > r[1] => Some(Shape::Circle(r)),
                            Tool::Arrow if size > 4.0 => Some(Shape::Arrow(a, b)),
                            Tool::Line if size > 4.0 => Some(Shape::Line { from: a, to: b, start_end: Default::default(), end_end: Default::default() }),
                            _ => None,
                        };
                        // A new drawing stays as drawn until the page shows it (it went for a moment).
                        if let Some(shape) = shape {
                            let m = markup(s, shape);
                            if add(s, page, m.clone()).is_some() {
                                linger(s, page, m, None);
                            }
                        }
                    }
                }
            }
            true
        }
    }
}

/// The pointer over the pages: a crosshair while a tool puts something down.
pub fn cursor(s: &App) -> Option<Cursor> {
    if let Some(c) = super::stamping::cursor(s).or_else(|| super::sign::cursor(s)) {
        return Some(c);
    }
    let mk = &s.edit.mk;
    let t = mk.tool;
    if t == Tool::Select && !super::text_box::typing(s) {
        // What's picked, or could be, moves where it's dragged; a text box's edges set its width.
        if let Some((side, _)) = mk.sizing {
            return Some(if side == Edge::Foot { Cursor::ResizeNs } else { Cursor::ResizeEw });
        }
        match mk.handling.as_ref().map(|h| h.0) {
            Some(Handle::Turn) => return Some(Cursor::Grabbing),
            Some(Handle::End(_)) => return Some(Cursor::Crosshair),
            None => {}
        }
        if mk.moving.is_some() {
            return Some(Cursor::Move);
        }
        return match mk.hover {
            Hover::Edge(Edge::Foot) => Some(Cursor::ResizeNs),
            Hover::Edge(_) => Some(Cursor::ResizeEw),
            Hover::Movable => Some(Cursor::Move),
            Hover::Handle(Handle::Turn) => Some(Cursor::Grab),
            Hover::Handle(Handle::End(_)) => Some(Cursor::Crosshair),
            Hover::Nothing => None,
        };
    }
    // Something picked being dragged (a note's marker, a shape): Move.
    if mk.moving.is_some_and(|(_, o)| o != [0.0, 0.0]) {
        return Some(Cursor::Move);
    }
    (!(t == Tool::Select || t == Tool::Text || t.marks())).then_some(Cursor::Crosshair)
}

/// The pointer at view point (x, y) of the pages with nothing armed (the viewer's hover): over an
/// annotation a drag moves, or a picked text box's edge. From the shown document's listing
/// (`Document::annot_at`): microseconds, no editor. True when that changed (the cursor with it).
pub fn hover(s: &mut App, x: f32, y: f32) -> bool {
    let h = (|| {
        let tab = s.tab()?;
        if s.edit.mk.tool != Tool::Select || tab.doc.is_none() || super::text_box::typing(s) {
            return None;
        }
        let page = tab.view.layout.to_page(Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y)).0;
        let l = &tab.view.layout;
        let pt = [((tab.view.scroll[0] + x - l.lefts.get(page)?) / l.zoom) as f64, ((tab.view.scroll[1] + y - l.tops.get(page)?) / l.zoom) as f64];
        if let Some(h) = handle_at(s, page, pt) {
            return Some(Hover::Handle(h));
        }
        if let Some((_, _, side)) = text_box_edge(s, page, pt) {
            return Some(Hover::Edge(side));
        }
        hit(s, page, pt).filter(|a| !a.text_mark()).map(|_| Hover::Movable)
    })()
    .unwrap_or(Hover::Nothing);
    std::mem::replace(&mut s.edit.mk.hover, h) != h
}

/// The picked text box's edge under page point `pt` of `page`: its left or right, or the foot
/// of one whose text fits it. The box, its rectangle, which edge.
fn text_box_edge(s: &App, page: usize, pt: [f64; 2]) -> Option<(usize, (Ref, [f64; 4]), Edge)> {
    let (p, a) = picked_annot(s).filter(|(p, _)| *p == page)?;
    let Shape::FreeText { rect, fit, .. } = a.markup?.shape else { return None };
    let grab = (EDGE_GRAB / s.tab()?.view.layout.zoom) as f64;
    if pt[1] < rect[1] - grab || pt[1] > rect[3] + grab || pt[0] < rect[0] - grab || pt[0] > rect[2] + grab {
        return None;
    }
    let side = if (pt[0] - rect[2]).abs() <= grab {
        Edge::Right
    } else if (pt[0] - rect[0]).abs() <= grab {
        Edge::Left
    } else if fit && (pt[1] - rect[3]).abs() <= grab {
        Edge::Foot
    } else {
        return None;
    };
    Some((p, (a.annot, rect), side))
}

/// Whether the turn handle flips below `rect` (when it would sit past the page's top edge).
fn turn_below(rect: [f64; 4], zoom: f32) -> bool {
    let up = ((2.0 + TURN_GAP) / zoom) as f64;
    rect[1] - up < 0.0
}

/// The picked drawing's handles on `page` and where they are (page space): a rectangle's, an
/// ellipse's, a polygon's or ink's turn above its outline's middle (or below at the page's top);
/// a line's or an arrow's two ends.
fn handles(s: &App, page: usize) -> Vec<(Handle, [f64; 2])> {
    let Some((_, a)) = picked_annot(s).filter(|(p, _)| *p == page) else { return vec![] };
    let (Some(m), Some(tab)) = (a.markup, s.tab()) else { return vec![] };
    if let Some([a, b]) = m.shape.ends() {
        return vec![(Handle::End(0), a), (Handle::End(1), b)];
    }
    if !matches!(m.shape, Shape::Ink(_) | Shape::PressureInk(_) | Shape::Square(_) | Shape::Circle(_) | Shape::Polygon(_)) {
        return vec![];
    }
    let up = ((2.0 + TURN_GAP) / tab.view.layout.zoom) as f64;
    let y = if turn_below(a.rect, tab.view.layout.zoom) { a.rect[3] + up } else { a.rect[1] - up };
    vec![(Handle::Turn, [(a.rect[0] + a.rect[2]) / 2.0, y])]
}

/// The picked drawing's handle under page point `pt` of `page`.
fn handle_at(s: &App, page: usize, pt: [f64; 2]) -> Option<Handle> {
    let grab = ((HANDLE + 4.0) / s.tab()?.view.layout.zoom) as f64;
    handles(s, page).into_iter().find(|(_, q)| (q[0] - pt[0]).hypot(q[1] - pt[1]) <= grab).map(|(h, _)| h)
}

/// The picked drawing's shape with handle `h` dragged to page point `pt`: turned about its
/// middle, the handle's way from its resting stalk (to 15° steps with Shift); or a line's end moved
/// there (to 45° steps from its other end with Shift, as it's drawn).
fn handled(a: &annots::PageAnnot, shape: &Shape, h: Handle, pt: [f64; 2], shift: bool, below: bool) -> Option<Shape> {
    match h {
        Handle::Turn => {
            let c = [(a.rect[0] + a.rect[2]) / 2.0, (a.rect[1] + a.rect[3]) / 2.0];
            let deg = (pt[1] - c[1]).atan2(pt[0] - c[0]).to_degrees() + if below { -90.0 } else { 90.0 };
            shape.rotated(if shift { (deg / 15.0).round() * 15.0 } else { deg })
        }
        Handle::End(i) => {
            let ends = shape.ends()?;
            let to = if shift { snapped(Tool::Line, ends[1 - i], pt) } else { pt };
            if to == ends[1 - i] {
                return None;
            }
            let [a0, b0] = ends;
            if i == 0 { shape.with_ends(to, b0) } else { shape.with_ends(a0, to) }
        }
    }
}

/// A text box is picked (Return types in it).
pub fn picked_text_box(s: &App) -> bool {
    !super::text_box::typing(s) && picked_annot(s).is_some_and(|(_, a)| matches!(a.markup.map(|m| m.shape), Some(Shape::FreeText { .. })))
}

/// Return on a picked text box: typed in, the caret at its end.
pub fn edit_picked(s: &mut App) {
    if let Some((page, r)) = s.edit.mk.picked {
        super::text_box::edit(s, page, r, None);
    }
}

/// The text box tool is armed (Return puts a box in the page in view).
pub fn boxing(s: &App) -> bool {
    s.edit.mk.tool == Tool::TextBox && !super::text_box::typing(s)
}

/// Return with the text box tool: a box in the middle of the page in view, typed in.
pub fn place_in_view(s: &mut App) {
    let viewport = s.viewport;
    let Some(tab) = s.tab() else { return };
    let page = tab.view.current_page(viewport);
    let Some(sz) = tab.view.layout.sizes.get(page).copied() else { return };
    s.edit.mk.tool = Tool::Select;
    super::text_box::place(s, page, [sz.w as f64 * 0.3, sz.h as f64 * 0.5], None);
}

/// An arrow key on what's picked: moved `d` points (one edit).
pub fn nudge(s: &mut App, d: [f64; 2]) {
    if let Some((page, a)) = picked_annot(s)
        && let Some(m) = a.markup
        && let Some(shape) = m.shape.shifted(d)
    {
        super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: Markup { shape, ..m }, date: annots::stamp().1 });
    } else {
        // A stamp or signature: its rectangle.
        super::stamping::nudge(s, d[0], d[1]);
    }
}

/// Something that moves is picked (the arrow keys move it): a markup's shape, a stamp.
pub fn nudgeable(s: &App) -> bool {
    !super::text_box::typing(s) && (picked_annot(s).is_some_and(|(_, a)| a.markup.is_some_and(|m| m.shape.shifted([0.0, 0.0]).is_some())) || super::stamping::picked_movable(s))
}

/// The colours, the ink or the note editor is open (each a popover with its own Esc).
pub fn popover_open(s: &App) -> bool {
    let mk = &s.edit.mk;
    mk.color_open || mk.ink_open || mk.fill_open || mk.note_open || mk.size_open
}

/// An annotation or an image is picked on the page.
pub fn picked(s: &App) -> bool {
    s.edit.mk.picked.is_some() || super::picture::current(s).is_some()
}

/// Esc on what's picked: let go of it.
pub fn let_go(s: &mut App) {
    s.edit.mk.handling = None;
    if !super::picture::reset(s) {
        s.edit.mk.picked = None;
    }
}

/// ⌫ on what's picked: the image, else the annotation.
pub fn delete_selected(s: &mut App) {
    if !super::picture::delete(s) {
        delete_picked(s);
    }
}

/// A tool other than Select is armed (Esc puts it down, leaving Drawing or a text mark).
pub fn armed(s: &App) -> bool {
    s.edit.mk.tool != Tool::Select && s.tab().is_some_and(|t| t.doc.is_some())
}

/// Redaction is the tool (⌫ takes back its last mark).
pub fn redacting(s: &App) -> bool {
    s.edit.mk.tool == Tool::Redact
}

// ---- Where the action happens ----

/// A strip's button: its icon and words, or in the danger colour.
pub fn strip_button(k: &Kit, glyph: Option<&'static Icon>, label: &str, danger: bool) -> Button {
    let b = Button::new(label.to_string()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large);
    let b = match glyph {
        Some(g) => b.icon(g),
        None => b,
    };
    if danger {
        let ink = k.c.danger.fg;
        b.skin_with(move |skin| skin.ink(ink).icon(ink))
    } else {
        b
    }
}

/// A strip of buttons floating over the pages, raised as a popover is.
pub fn strip(key: &str, k: &Kit, items: Vec<El>) -> El {
    let r = row().key(key.to_string()).min_h(36.0).padding(4.0).gaps(4.0, 2.0).center_y().flex_wrap().shrink().min_w(0.0).radius(10.0).fill(k.c.bg_base).border(1.0, k.c.border_base).hit().children(items);
    k.elevate(r, &k.elevation.floating)
}

pub fn strip_rule(k: &Kit) -> El {
    el().w(1.0).h(16.0).mx(4.0).fill(k.c.border_muted)
}



/// The colours' popover over a strip's Colour (`ink`: the drawing pill's).
fn colours(s: &App, k: &Kit, ink: bool) -> Popover {
    let (i, open, key) = if ink { (s.edit.mk.ink, s.edit.mk.ink_open, "pill-colours") } else { (current_color(s), s.edit.mk.color_open, "strip-colours") };
    let trigger = strip_button(k, None, t::colour(), false)
        .label_with(move |font, ink_| row().gap(6.0).center_y().child(swatch(color(i, !ink), 14.0, crate::chrome::kit(false))).child(text(t::colour()).font(font).color(ink_)))
        .on_press(move |s: &mut App| {
            let mk = &mut s.edit.mk;
            if ink { mk.ink_open = !mk.ink_open } else { mk.color_open = !mk.color_open }
        })
        .build(k)
        .key(format!("{key}-button"))
        .preserve_focus_on_press(true);
    let placement = if ink { Placement::Top } else { Placement::BottomStart };
    // Closed with the box being typed in, its field takes the keys again.
    Popover::new(key).label(t::colour()).trigger(trigger).open(open).placement(placement).on_close(move |s: &mut App| {
        if ink {
            s.edit.mk.ink_open = false
        } else {
            s.edit.mk.color_open = false;
            s.edit.tb.focus |= super::text_box::typing(s);
        }
    })
}

/// Draw's Fill over its pill, with Rectangle: none (the outline alone) or a colour inside.
fn fills(s: &App, k: &Kit) -> Popover {
    let now = s.edit.mk.fill;
    let trigger = strip_button(k, None, t::markup_fill(), false)
        .label_with(move |font, ink| row().gap(6.0).center_y().child(fill_swatch(now, 14.0, crate::chrome::kit(false))).child(text(t::markup_fill()).font(font).color(ink)))
        .on_press(|s: &mut App| s.edit.mk.fill_open = !s.edit.mk.fill_open)
        .build(k)
        .key("pill-fills-button")
        .preserve_focus_on_press(true);
    Popover::new("pill-fills").label(t::markup_fill()).trigger(trigger).open(s.edit.mk.fill_open).placement(Placement::Top).on_close(|s: &mut App| s.edit.mk.fill_open = false)
}

/// The colours, the sizes or the menu of a text box being typed in are open (its field gives them
/// the keys and stays).
pub fn choosing(s: &App) -> bool {
    s.edit.mk.color_open || s.edit.mk.size_open || (super::text_box::typing(s) && s.own_menu.is_some())
}

/// Rewrap after a width, size or family change. A box drawn to fit keeps its height.
fn reflow_box(s: &mut App, page: usize, a: &annots::PageAnnot, mut m: Markup) {
    let Shape::FreeText { rect, size, fit, font, .. } = &mut m.shape else { return };
    let text = m.contents.as_deref().unwrap_or_default();
    let set = super::text_box::set_size(text, *rect, *size, *fit, font.as_ref());
    match annots::text_box_preview_with_font(text, *rect, set, font.as_ref()) {
        Ok(p) => {
            if !*fit {
                rect[3] = rect[1] + p.height;
            }
            let op = Op::EditMarkup { page, annot: a.annot, markup: m.clone(), date: annots::stamp().1 };
            super::text_box::apply_moved(s, page, a, &m, op);
        }
        Err(e) => s.edit.error = Some(e.to_string()),
    }
}

pub(super) fn pick_size(s: &mut App, v: f64) {
    (s.edit.mk.size, s.edit.mk.size_open) = (v, false);
    if super::text_box::restyle(s, Some(v), None, None) {
        return;
    }
    if let Some((page, a)) = picked_annot(s)
        && let Some(mut m) = a.markup.clone()
        && let Shape::FreeText { size, .. } = &mut m.shape
        && *size != v
    {
        *size = v;
        reflow_box(s, page, &a, m);
    }
}

pub fn pick_font(s: &mut App, font: Option<FontSpec>) {
    let font = annots::normalize_text_box_font(font);
    s.edit.mk.font = font.clone();
    if super::text_box::restyle(s, None, None, Some(font.clone())) {
        return;
    }
    if let Some((page, a)) = picked_annot(s)
        && let Some(mut m) = a.markup.clone()
        && let Shape::FreeText { font: old, .. } = &mut m.shape
        && !same_font(old, &font)
    {
        *old = font;
        reflow_box(s, page, &a, m);
    }
}

fn same_font(a: &Option<FontSpec>, b: &Option<FontSpec>) -> bool {
    match (a, b) {
        (Some(FontSpec::System(a)), Some(FontSpec::System(b))) => a.eq_ignore_ascii_case(b),
        _ => a == b,
    }
}

fn font_submenu(s: &App, page: Option<usize>, current: &Option<FontSpec>) -> (Vec<crate::own_menu::Row>, Vec<Option<FontSpec>>) {
    use crate::own_menu::{Item, Rows};
    let mut fonts = page.and_then(|p| s.tab()?.edit.editor.as_ref().map(|ed| annots::page_font_families(&ed.doc, p))).unwrap_or_default();
    let on_page = fonts.len();
    for font in annots::common_text_box_fonts().into_iter().chain([current.clone()]) {
        if !fonts.iter().any(|other| same_font(other, &font)) {
            fonts.push(font);
        }
    }
    let mut rows = Rows::new();
    for (i, font) in fonts.iter().enumerate() {
        if i == on_page {
            rows = rows.group();
        }
        rows = rows.item(Item::new(format!("font-{i}"), annots::text_box_font_label(font.as_ref())).checked(same_font(font, current)));
    }
    (rows.done(), fonts)
}

fn colour_item(now: usize, light: bool) -> crate::own_menu::Item {
    use crate::own_menu::{Item, Row};
    let swatches = COLORS.iter().enumerate().map(|(i, (name, _))| Row::Item(Item::new(format!("colour-{i}"), name.text()).swatch(color(i, light)).checked(i == now))).collect();
    Item::new("colours", t::colour()).swatch(color(now, light)).submenu(swatches)
}

fn text_rows(s: &App, page: Option<usize>, size: f64, font: &Option<FontSpec>, ink: usize) -> (crate::own_menu::Rows, Vec<Option<FontSpec>>) {
    use crate::own_menu::{Item, Row, Rows};
    let (families, fonts) = font_submenu(s, page, font);
    let presets = SIZES.iter().map(|v| Row::Item(Item::new(format!("size-{v}"), format!("{v:.0}")).checked((*v - size).abs() < 0.01))).collect();
    let rows = Rows::new().item(Item::new("fonts", t::markup_text_font()).submenu(families)).item(Item::new("sizes", t::markup_text_size()).submenu(presets)).item(colour_item(ink, false));
    (rows, fonts)
}

fn pick_text_option(s: &mut App, picked: &str, fonts: &[Option<FontSpec>], new_box: bool) {
    if let Some(font) = picked.strip_prefix("font-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| fonts.get(i)) {
        pick_font(s, font.clone());
    } else if let Some(v) = picked.strip_prefix("size-").and_then(|v| v.parse::<f64>().ok()) {
        pick_size(s, v);
    } else if let Some(i) = picked.strip_prefix("colour-").and_then(|i| i.parse::<usize>().ok()) {
        if new_box {
            s.edit.mk.ink = i;
        } else {
            pick_color(s, i);
        }
    } else {
        return;
    }
    if new_box && s.edit.mk.tool != Tool::TextBox {
        set_tool(s, Tool::TextBox);
    }
}

pub fn text_box_arrow(s: &App, k: &Kit, joined: bool) -> El {
    crate::tools::arrow_button(k, "text-box-arrow", t::text_box(), crate::own_menu::open_under(s, "text-box-arrow"), joined, open_text_box_options)
}

pub(super) fn open_text_box_options(s: &mut App) {
    use crate::own_menu::At;
    let _ = super::editor(s);
    let active = s.edit.tb.open.as_ref().map(|o| (o.page, o.size, o.font.clone())).or_else(|| {
        let (page, a) = picked_annot(s)?;
        let Shape::FreeText { size, font, .. } = a.markup?.shape else { return None };
        Some((page, size, font))
    });
    let new_box = active.is_none();
    let (rows, fonts) = match active {
        Some((page, size, font)) => text_rows(s, Some(page), size, &font, current_color(s)),
        None => text_rows(s, s.tab().map(|t| t.view.current_page(s.viewport)), s.edit.mk.size, &s.edit.mk.font, s.edit.mk.ink),
    };
    crate::own_menu::open(s, t::markup_text_box(), rows.done(), At::Under("text-box-arrow".into()), move |s, picked, _| pick_text_option(s, picked, &fonts, new_box));
}

/// The colour a strip shows: the box being typed in's or the picked annotation's (as near as the
/// six go), else the last used.
fn current_color(s: &App) -> usize {
    let (now, light) = match (super::text_box::style(s), picked_annot(s).and_then(|(_, a)| a.markup)) {
        (Some((_, c, _)), _) => (c, false),
        (None, Some(m)) => (m.color, matches!(m.shape, Shape::Highlight(_) | Shape::Note(_))),
        (None, None) => return s.edit.mk.color,
    };
    let near = |i: usize| {
        let c = rgb(color(i, light));
        (0..3).map(|j| (c[j] - now[j]).abs()).sum::<f64>()
    };
    (0..COLORS.len()).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0)
}

/// A right-click on the pages at view point (`x`, `y`): the annotation there (not a stamp,
/// which has its own) is picked and its menu opens at `at`. False when there's none.
pub fn context_menu(s: &mut App, x: f32, y: f32, at: crate::own_menu::At) -> bool {
    let Some(tab) = s.tab() else { return false };
    if tab.doc.is_none() || tab.view.layout.is_empty() || tab.view.layout.arrange.grid() || s.edit.mk.tool != Tool::Select {
        return false;
    }
    let (page, p) = tab.view.layout.to_page(reader_core::Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y));
    let Some(r) = pick(s, page, [p.x as f64, p.y as f64]) else { return false };
    close_note(s);
    s.edit.pi.picked = None;
    s.edit.mk.handling = None;
    s.edit.mk.picked = Some((page, r));
    open_menu(s, at);
    true
}

/// The picked annotation's menu (a right-click on it or its marker; the menu keys): its words
/// (Add note, or Edit text where it has some), its colour, a text box's font and size, Delete.
pub fn open_menu(s: &mut App, at: crate::own_menu::At) {
    use crate::own_menu::{Item, Row, Rows};
    let Some((page, a)) = picked_annot(s) else { return };
    let Some(m) = a.markup else {
        // Something without a shape here (a link's box, a field): only Delete.
        let rows = Rows::new().item(Item::new("delete", t::pages_delete()).icon(&ic::TRASH).shortcut_of("delete-selected").danger()).done();
        crate::own_menu::open(s, t::pages_delete(), rows, at, |s, _, _| delete_picked(s));
        return;
    };
    let light = matches!(m.shape, Shape::Highlight(_) | Shape::Note(_));
    let words = matches!(m.shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_) | Shape::Note(_));
    let now = current_color(s);
    let (mut rows, fonts) = if let Shape::FreeText { size, ref font, .. } = m.shape { text_rows(s, Some(page), size, font, now) } else { (Rows::new(), Vec::new()) };
    if words {
        let label = if m.contents.is_some() || matches!(m.shape, Shape::Note(_)) { t::markup_edit_text() } else { t::add_note() };
        rows = rows.item(Item::new("words", label).icon(&super::text_edit::ICON)).group();
    }
    if !matches!(m.shape, Shape::FreeText { .. }) {
        rows = rows.item(colour_item(now, light));
    }
    if filled(&m.shape) {
        let now = current_fill(s);
        // None's swatch is an empty ring (White's is filled), so the words line up.
        let none = Row::Item(Item::new("fill-none", t::markup_fill_none()).swatch(Color::TRANSPARENT).checked(now.is_none()));
        let fills = std::iter::once(none).chain((0..FILLS).map(|i| Row::Item(Item::new(format!("fill-{i}"), fill_name(i)).swatch(fill(i)).checked(now == Some(i))))).collect();
        rows = rows.item(Item::new("fills", t::markup_fill()).swatch(now.map_or(Color::TRANSPARENT, fill)).submenu(fills));
    }
    if draws_lines(&m.shape) {
        rows = rows.item(Item::new("widths", t::markup_line_width()).submenu(width_rows(m.width)));
    }
    if matches!(m.shape, Shape::FreeText { .. }) {
        // To paste here or into another document (`text_box::copy`).
        rows = rows.group().item(Item::new("copy", t::copy()).icon(&ic::COPY).shortcut_of("copy-text-box"));
    }
    let rows = rows.group().item(Item::new("delete", t::pages_delete()).icon(&ic::TRASH).shortcut_of("delete-selected").danger()).done();
    crate::own_menu::open(s, t::colour(), rows, at, move |s, picked, tx| match picked {
        "words" => open_note(s),
        "copy" => super::text_box::copy(s, tx),
        "delete" => delete_picked(s),
        "fill-none" => pick_fill(s, None),
        c if c.starts_with("fill-") => {
            if let Ok(i) = c["fill-".len()..].parse::<usize>() {
                pick_fill(s, Some(i));
            }
        }
        c if c.starts_with("width-") => {
            if let Ok(w) = c["width-".len()..].parse::<f64>() {
                pick_width(s, w);
            }
        }
        _ => pick_text_option(s, picked, &fonts, false),
    });
}

/// The box takes its new style as it's typed, with the keys going back to it.
pub fn typing_menu(s: &mut App, at: crate::own_menu::At) {
    use crate::own_menu::Item;
    let Some(o) = &s.edit.tb.open else { return };
    let (rows, fonts) = text_rows(s, Some(o.page), o.size, &o.font, current_color(s));
    let rows = rows.group().item(Item::new("delete", t::pages_delete()).icon(&ic::TRASH).danger()).done();
    crate::own_menu::open(s, t::markup_text_box(), rows, at, move |s, picked, _| {
        if picked == "delete" {
            super::text_box::discard(s);
        } else {
            pick_text_option(s, picked, &fonts, false);
        }
    });
}

/// The typed-in box's menu from the keyboard (Shift+F10, the Menu key, the palette): under it.
pub fn typing_menu_from_keys(s: &mut App) {
    if let Some((x, y)) = super::text_box::menu_point(s) {
        typing_menu(s, crate::own_menu::At::Point(x, y));
    }
}

/// The picked annotation's menu from the keyboard (Shift+F10, the Menu key): under its marker
/// when it has one (a note, a comment on words), else under it; a stamp's own.
pub fn menu_from_keys(s: &mut App) {
    let Some((page, a)) = picked_annot(s) else { return };
    let Some(tab) = s.tab() else { return };
    let (l, scroll, canvas) = (&tab.view.layout, tab.view.scroll, s.canvas_at);
    if page >= l.len() {
        return;
    }
    let (z, r) = (l.zoom, l.page_rect(page));
    let (x, y) = match super::notes::picked_marker(s, z) {
        Some((mx, my, side)) => (mx, my + side),
        None if a.subtype == "Text" => (a.rect[0] as f32 * z, a.rect[1] as f32 * z + super::notes::MARKER),
        None => (a.rect[0] as f32 * z, a.rect[3] as f32 * z),
    };
    let at = crate::own_menu::At::Point(canvas[0] + r.x0 + x - scroll[0], canvas[1] + r.y0 + y - scroll[1] + 4.0);
    if super::stamping::picked_stamp(s) {
        super::stamping::open_menu_at(s, at);
    } else {
        open_menu(s, at);
    }
}

/// Drawing's pill at the foot of the pages, or redaction's while its tool is on or anything is
/// marked.
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let mk = &s.edit.mk;
    let tool_b = |t_: Tool, glyph: &'static Icon, label: &'static str| {
        strip_button(k, Some(glyph), label, false).pressed(mk.tool == t_).on_press(move |s: &mut App| set_tool(s, t_)).build(k).key(format!("pill-{label}")).preserve_focus_on_press(true)
    };
    let done = Button::new(t::done()).variant(ButtonVariant::Submit).control_size(ControlSize::Large).on_press(|s: &mut App| set_tool(s, Tool::Select)).build(k).key("pill-done").preserve_focus_on_press(true);
    let items = if mk.tool.draws() {
        let mut items = vec![
            tool_b(Tool::Ink, &INK, t::pen()),
            tool_b(Tool::Rect, &RECT, t::markup_rectangle()),
            tool_b(Tool::Ellipse, &ELLIPSE, t::markup_ellipse()),
            tool_b(Tool::Arrow, &ic::ARROW_UP_RIGHT, t::markup_arrow()),
            tool_b(Tool::Line, &LINE, t::markup_line()),
            strip_rule(k),
            colours(s, k, true).build(k, &mut Vec::new()),
        ];
        // Only rectangles and ellipses are filled: Fill shows with them.
        if matches!(mk.tool, Tool::Rect | Tool::Ellipse) {
            items.push(fills(s, k).build(k, &mut Vec::new()));
        }
        items.extend([
            strip_rule(k),
            strip_button(k, Some(&UNDO), t::undo(), false).shortcut(crate::keymap::label("undo")).on_press(super::undo).build(k).key("pill-undo").preserve_focus_on_press(true),
            el().w(4.0),
            done,
        ]);
        items
    } else {
        let redact = mk.tool == Tool::Redact;
        let controls = super::redact::controls(s, k, redact)?;
        vec![controls].into_iter().chain(redact.then_some(done)).collect()
    };
    Some(row().key("pill-bar").pin(Some(crate::chrome::INSET), None, Some(crate::chrome::INSET), Some(20.0)).justify_center().child(strip("markup-pill", k, items).min_h(44.0).radius(22.0).px(6.0)))
}

pub fn swatch(c: Color, size: f32, k: &Kit) -> El {
    el().size(size, size).radius(size / 2.0).fill(c).border(1.0, k.c.border_base)
}

/// Fill `f`'s swatch; none's is an empty one struck through (White's is empty too).
pub fn fill_swatch(f: Option<usize>, size: f32, k: &Kit) -> El {
    match f {
        Some(i) => swatch(fill(i), size, k),
        None => {
            let (a, b) = (size * 0.22, size * 0.78);
            let slash = Drawn::new().line([a, b], [b, a], 1.25, LineCap::Round, k.c.text_faint);
            swatch(Color::TRANSPARENT, size, k).child(canvas(slash).absolute(0.0, 0.0).size(size, size))
        }
    }
}

/// The colours, the note editor and the forms' and signatures' layers, in the window's layer.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    super::forms::layers(s, k, layer);
    super::sign::layers(s, k, layer);
    super::stamping::layers(s, k, layer);
    let mk = &s.edit.mk;
    for ink in [false, true] {
        if !(if ink { mk.ink_open } else { mk.color_open }) {
            continue;
        }
        let at = if ink { mk.ink } else { current_color(s) };
        // A roving group: Left and Right between the swatches, Tab and the popover's first focus on
        // the current one; Space or Return picks.
        let swatches = row().gap(6.0).focus_group().children((0..COLORS.len()).map(|i| {
            let ring = if i == at { k.c.border_focus } else { Color { a: 0.0, ..k.c.border_focus } };
            let e = el().key(format!("color-{i}")).role("button").label(COLORS[i].0.text()).help(COLORS[i].0.text()).focusable(true).press_on_return().focus_selected(i == at);
            if i == at { e.autofocus() } else { e }.padding(2.0).radius(12.0).border(2.0, ring).child(swatch(color(i, !ink), 18.0, k)).on_press(move |s: &mut App| {
                if ink {
                    (s.edit.mk.ink, s.edit.mk.ink_open) = (i, false);
                } else {
                    pick_color(s, i);
                }
            })
        }));
        let _ = colours(s, k, ink).padding(8.0).child(swatches).build(k, layer);
    }
    if mk.fill_open {
        let at = mk.fill;
        // As the colours: a roving group, the current one focused first.
        let swatches = row().gap(6.0).focus_group().children(std::iter::once(None).chain((0..FILLS).map(Some)).map(|f| {
            let (name, on) = (f.map_or(t::markup_fill_none(), fill_name), f == at);
            let ring = if on { k.c.border_focus } else { Color { a: 0.0, ..k.c.border_focus } };
            let e = el().key(f.map_or("fill-none".to_string(), |i| format!("fill-{i}"))).role("button").label(name).help(name).focusable(true).press_on_return().focus_selected(on);
            if on { e.autofocus() } else { e }.padding(2.0).radius(12.0).border(2.0, ring).child(fill_swatch(f, 18.0, k)).on_press(move |s: &mut App| pick_fill(s, f))
        }));
        let _ = fills(s, k).padding(8.0).child(swatches).build(k, layer);
    }
    if mk.note_open {
        let field = text_input(&mk.note, k.ty.ui)
            .key("note-text")
            .placeholder(t::markup_note().to_string(), k.c.text_faint)
            // The bubble's width while there is room for it, and the bubble's own when Rune
            // narrows it to fit the window (in its row, below): it kept this width then, and
            // stood out past the bubble's edge.
            .w(NOTE_W)
            .shrink()
            .min_w(0.0)
            .min_h(72.0)
            .max_lines(12)
            .px(8.0)
            .py(6.0)
            .radius(k.radius.md)
            .fill(k.c.bg_base)
            .border(1.0, k.c.border_base)
            .color(k.c.text_base)
            .caret(k.c.text_base, k.selection())
            .on_edit(|s: &mut App| &mut s.edit.mk.note)
            // Esc closes it as Done does (its text kept; a text box left empty goes): the popover's
            // own, through `on_close` (`keymap.rs`'s Popup layer).
            ;
        // A note's or a highlight's: who wrote it and when, the colour it was given, its replies
        // (other apps'), and its colours. A text box's bubble is its words alone.
        let picked = picked_annot(s);
        let texty_box = picked.as_ref().and_then(|(_, a)| a.markup.as_ref()).is_some_and(|m| matches!(m.shape, Shape::FreeText { .. }));
        let note = (!texty_box).then(|| super::notes::picked(s).and_then(|(p, i)| super::notes::note(s, p, i))).flatten();
        let c = &k.c;
        let head = note.as_ref().map(|n| (super::notes::byline(&n.annot), n.annot.color)).filter(|(by, _)| !by.is_empty()).map(|(by, colour)| {
            row().key("note-head").w_full().pb(6.0).gap(6.0).center_y().children(super::notes::dot(colour, k)).child(text(by).font(k.ty.small).color(c.text_faint).wrap().shrink().min_w(0.0))
        });
        let replies = note.iter().flat_map(|n| n.replies.iter()).map(|r| {
            rune::col().w_full().pt(8.0).gap(2.0).child(text(super::notes::byline(r)).font(k.ty.small).color(c.text_faint).wrap()).child(text(r.contents.clone().unwrap_or_default()).font(k.ty.ui).color(c.text_base).wrap())
        });
        let current = current_color(s);
        let swatches = (!texty_box).then(|| {
            row().key("note-colours").gap(4.0).focus_group().children((0..COLORS.len()).map(|i| {
                let ring = if i == current { c.border_focus } else { Color { a: 0.0, ..c.border_focus } };
                el().key(format!("note-colour-{i}")).role("button").label(COLORS[i].0.text()).help(COLORS[i].0.text()).focusable(true).press_on_return().focus_selected(i == current).padding(2.0).radius(10.0).border(2.0, ring).child(swatch(color(i, true), 14.0, k)).on_press(move |s: &mut App| pick_color(s, i))
            }))
        });
        let actions = row()
            .w_full()
            .pt(8.0)
            .gap(4.0)
            .center_y()
            .children(swatches)
            .child(el().grow(1.0))
            .child(IconButton::new(&ic::TRASH).variant(IconButtonVariant::GhostMuted).help(t::markup_delete_note()).on_press(delete_picked).build(k).key("note-delete"))
            .child(Button::new(t::done()).variant(ButtonVariant::Submit).control_size(ControlSize::Regular).on_press(close_note).build(k).key("note-done"));
        // A comment's bubble opens under its line, so its words stay in sight; a note's beside it.
        let on_words = picked.as_ref().and_then(|(_, a)| a.markup.as_ref()).is_some_and(|m| matches!(m.shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_)));
        // The bubble's body is the field's width and its padding.
        let placement = match bubble_anchor_span(s) {
            _ if on_words => Placement::BottomStart,
            Some(span) => crate::chrome::beside_or_under(s, span, NOTE_W + 20.0, Placement::RightStart),
            None => Placement::RightStart,
        };
        let _ = Popover::new("markup-note").label(t::markup_note()).trigger(el()).open(true).placement(placement).on_close_tx(close_from).padding(10.0).child(rune::col().key("note-bubble").max_w(NOTE_W).children(head).child(row().w_full().child(field)).children(replies).child(actions)).build(k, layer);
    }
}

/// The note bubble's body across: its field's width, and the most its other rows take (a long
/// author or reply wraps in it).
const NOTE_W: f32 = 260.0;

/// The left and right edges, in the window, of what the bubble is anchored to (`overlay`'s
/// `markup-note-trigger`): the picked note's marker, else the picked annotation's outline.
fn bubble_anchor_span(s: &App) -> Option<[f32; 2]> {
    if let Some(span) = super::notes::picked_marker_span(s) {
        return Some(span);
    }
    let (page, r) = picked_annot(s).map(|(page, a)| (page, a.rect))?;
    let z = s.tab()?.view.layout.zoom;
    let (x, _) = super::notes::window_point(s, page, r[0] as f32 * z - 2.0, r[1] as f32 * z)?;
    Some([x, x + (r[2] - r[0]) as f32 * z + 4.0])
}

/// What markup draws on page `i` (at zoom `z`): the shape being drawn, the picked annotation's
/// outline (where it would go while it's dragged), and the strips for the selection or it.
pub fn overlay(s: &App, i: usize, z: f32, k: &Kit, mut e: El) -> El {
    let paper = crate::chrome::kit(s.dark_pages());
    e = super::forms::overlay(s, i, z, paper, e);
    e = super::picture::page(s, i, z, k, e);
    e = super::text_edit::linger(s, i, z, e);
    let Some(tab) = s.tab() else { return e };
    let Some(sz) = tab.view.layout.sizes.get(i) else { return e };
    let (w, h) = (sz.w * z, sz.h * z);
    let mk = &s.edit.mk;
    e = super::redact::overlay(s, i, z, paper, e);
    if let Some((p, pts)) = &mk.drawing
        && *p == i
    {
        let c = as_written(color(mk.ink, false), tab.view.page_theme);
        let zp = |q: &[f64; 2]| [q[0] as f32 * z, q[1] as f32 * z];
        let lw = mk.width as f32 * z;
        let (a, b) = (zp(&pts[0]), zp(pts.last().unwrap_or(&pts[0])));
        let shape = match mk.tool {
            Tool::Ink => Drawn::new().stroke(pts.iter().map(zp).collect::<Vec<_>>(), lw, c),
            Tool::Rect | Tool::Ellipse => {
                let (p, q) = (pts[0], *pts.last().unwrap_or(&pts[0]));
                let r = [p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])];
                let m = markup(s, if mk.tool == Tool::Rect { Shape::Square(r) } else { Shape::Circle(r) });
                preview(&m, &m.shape, z, tab.view.page_theme)
            }
            Tool::Redact => Drawn::new().stroke(vec![a, [b[0], a[1]], b, [a[0], b[1]], a], 1.5, paper.c.border_strong),
            Tool::Line => Drawn::new().line(a, b, lw, LineCap::Round, c),
            _ => arrow(a, b, lw, (mk.width as f32 * 4.0).max(8.0) * z, c),
        };
        e = e.child(canvas(shape).key("markup-drawing").absolute(0.0, 0.0).size(w, h));
    }
    // The text box being drawn: the box letting go makes, as the drag goes (`text_box::dragged`).
    if let Some((p, from, to)) = mk.boxing
        && p == i
        && let Some((r, _)) = super::text_box::dragged(from, to, mk.size, z)
    {
        let [x0, y0, x1, y1] = r.map(|v| v as f32 * z);
        e = e.child(el().key("text-box-drawing").absolute(x0 - 2.0, y0 - 2.0).size(x1 - x0 + 4.0, y1 - y0 + 4.0).radius(2.0).border(1.5, k.c.border_focus));
    }
    e = super::sign::overlay(s, i, z, k, e);
    e = super::stamping::overlay(s, i, z, k, e);
    e = super::text_edit::overlay(s, i, z, k, e);
    e = super::text_box::overlay(s, i, z, k, e);
    if let Some(l) = mk.linger.as_ref()
        && l.page == i
        && l.z == z
        && l.tab == tab.id
        && l.theme == tab.view.page_theme
        && tab.doc.as_ref().is_some_and(|d| d.id() == l.doc && d.layer_generation() == l.layers)
        && !crate::tiles::page_current(s, i)
    {
        if let Some(u) = &l.under {
            e = super::text_box::draw_under(e, "markup-linger-under", u);
        }
        e = e.child(canvas(preview(&l.markup, &l.markup.shape, z, l.theme)).key("markup-linger").absolute(0.0, 0.0).size(w, h));
    }
    // A handle being dragged: the drawing as it would be, over the page drawn without it.
    if let Some((_, shape)) = &mk.handling
        && let Some((p, a)) = picked_annot(s)
        && p == i
        && let Some(m) = a.markup.as_ref()
    {
        if let Some(u) = super::text_box::under(s, i, a.annot, a.rect, z) {
            e = super::text_box::draw_under(e, "markup-handled-under", &u);
        }
        e = e.child(canvas(preview(m, shape, z, tab.view.page_theme)).key("markup-handled").absolute(0.0, 0.0).size(w, h));
    } else if let Some((p, a)) = picked_annot(s)
        && p == i
        && !super::sign::frames(&a.subtype)
        && !super::text_box::typing(s)
    {
        let off = mk.moving.map_or([0.0, 0.0], |(_, o)| o);
        // A drawing being dragged goes with its frame, over the page drawn without it.
        if off != [0.0, 0.0]
            && let Some(m) = a.markup.as_ref().filter(|m| previewable(m))
            && let Some(shape) = m.shape.shifted(off)
        {
            if let Some(u) = super::text_box::under(s, i, a.annot, a.rect, z) {
                e = super::text_box::draw_under(e, "markup-handled-under", &u);
            }
            e = e.child(canvas(preview(m, &shape, z, tab.view.page_theme)).key("markup-handled").absolute(0.0, 0.0).size(w, h));
        }
        let mut r = [a.rect[0] + off[0], a.rect[1] + off[1], a.rect[2] + off[0], a.rect[3] + off[1]];
        // A text box: its text goes with its frame as it's dragged or made wider, over the page
        // drawn without it where it was; and its width's handles, at its left and right.
        let text_box = a.markup.as_ref().and_then(|m| if let Shape::FreeText { rect, size, fit, ref font, .. } = m.shape { Some((m, rect, size, fit, font)) } else { None });
        if let Some((m, rect, size, fit, font)) = text_box {
            r = mk.sizing.map_or([rect[0] + off[0], rect[1] + off[1], rect[2] + off[0], rect[3] + off[1]], |(_, r)| r);
            if r != rect
                && let Some(d) = super::text_box::shown(s, m.contents.as_deref().unwrap_or(""), r, size, fit, font.as_ref(), m.color, z)
            {
                // One whose text fits it keeps the height it's given.
                if !fit {
                    r[3] = r[1] + d.preview.height;
                }
                let under = super::text_box::under(s, i, a.annot, rect, z);
                e = super::text_box::draw(e, "text-box-moved", &d, under.as_deref());
            }
        }
        let (x0, y0) = (r[0] as f32 * z - 2.0, r[1] as f32 * z - 2.0);
        let (rw, rh) = ((r[2] - r[0]) as f32 * z + 4.0, (r[3] - r[1]) as f32 * z + 4.0);
        // A note is its marker, of one size at any zoom, ringed there (`notes::layer`), its
        // bubble beside it; so is a comment on words, its words outlined here, each line.
        let mut marker = a.subtype == "Text";
        if !marker
            && let Some(m) = a.markup.as_ref().filter(|m| m.contents.is_some() && matches!(m.shape, Shape::Highlight(_) | Shape::Underline(_) | Shape::StrikeOut(_)))
            && super::notes::picked_marker(s, z).is_some()
        {
            if let Shape::Highlight(rs) | Shape::Underline(rs) | Shape::StrikeOut(rs) = &m.shape {
                for l in rs {
                    e = e.child(el().absolute(l[0] as f32 * z - 2.0, l[1] as f32 * z - 1.0).size((l[2] - l[0]) as f32 * z + 4.0, (l[3] - l[1]) as f32 * z + 2.0).radius(2.0).border(1.5, k.c.border_focus));
                }
            }
            marker = true;
        }
        // Keyed as rune-kit keys a popover's trigger: the note editor's anchor, and where the
        // menu keys open its menu.
        if !marker {
            e = e.child(el().key("markup-note-trigger").absolute(x0, y0).size(rw, rh).radius(2.0).border(1.5, k.c.border_focus));
        }
        // A drawing's handles (`handles`): a line's ends; the turn handle on a stalk over the outline.
        // One vector drawing at the points themselves: boxes snapped the 1.5-point stalk to a
        // pixel, a point or two beside its dot's middle.
        let hs = handles(s, i);
        if off == [0.0, 0.0] && !hs.is_empty() {
            let below = turn_below(a.rect, z);
            let ring = |x: f32, y: f32, r: f32| (0..=32).map(|n| (n as f32 * std::f32::consts::TAU / 32.0).sin_cos()).map(|(sn, cs)| [x + r * cs, y + r * sn]).collect::<Vec<_>>();
            let d = hs.iter().fold(Drawn::new(), |d, (hd, q)| {
                let (x, y) = (q[0] as f32 * z, q[1] as f32 * z);
                let d = if *hd == Handle::Turn {
                    let dir = if below { -1.0 } else { 1.0 };
                    d.line([x, y + dir * HANDLE], [x, y + dir * TURN_GAP], 1.5, LineCap::Butt, k.c.border_focus)
                } else {
                    d
                };
                d.fill(ring(x, y, HANDLE), k.c.bg_base).stroke(ring(x, y, HANDLE - 0.75), 1.5, k.c.border_focus)
            });
            e = e.child(canvas(d).key("markup-handles").absolute(0.0, 0.0).size(w, h));
        }
        if let Some((.., fit, _)) = text_box {
            let foot = fit.then_some(("foot", x0 + rw / 2.0, y0 + rh));
            for (side, x, y) in [("left", x0, y0 + rh / 2.0), ("right", x0 + rw, y0 + rh / 2.0)].into_iter().chain(foot) {
                e = e.child(el().key(format!("text-box-{side}")).absolute(x - 3.5, y - 3.5).size(7.0, 7.0).radius(3.5).fill(k.c.bg_base).border(1.5, k.c.border_focus));
            }
        }
    }
    // What an agent is working on, over everything on the page but the strips.
    e = crate::agents::view::pointers(s, i, z, paper, e);
    e = crate::reading::view::page_mark(s, i, z, k, e);
    e
}

/// An arrow from `a` to `b` (view space): its line and its open head, `head` long (as the file's,
/// `annots::head_len`, 30° each side).
fn arrow(a: [f32; 2], b: [f32; 2], lw: f32, head: f32, c: Color) -> Drawn {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (ux, uy) = (dx / len, dy / len);
    let (cs, sn) = (0.866f32, 0.5f32);
    let w1 = [b[0] + head * (ux * cs - uy * sn), b[1] + head * (ux * sn + uy * cs)];
    let w2 = [b[0] + head * (ux * cs + uy * sn), b[1] + head * (-ux * sn + uy * cs)];
    Drawn::new().line(a, b, lw, LineCap::Round, c).stroke(vec![w1, b, w2], lw, c)
}

/// `shape` drawn in `m`'s colours and width at zoom `z`: a picked drawing as its handle turns it
/// or moves a line's end, before the edit is written.
fn preview(m: &Markup, shape: &Shape, z: f32, theme: reader_core::PageTheme) -> Drawn {
    let paint = |c: [f64; 3]| as_written(Color { r: c[0] as f32, g: c[1] as f32, b: c[2] as f32, a: 1.0 }, theme);
    let (c, lw) = (paint(m.color), m.width as f32 * z);
    let zp = |q: &[f64; 2]| [q[0] as f32 * z, q[1] as f32 * z];
    let closed = |pts: Vec<[f32; 2]>| {
        let d = match m.fill_color {
            Some(f) => Drawn::new().fill(pts.clone(), paint(f)),
            None => Drawn::new(),
        };
        d.stroke(pts.iter().chain(pts.first()).copied().collect::<Vec<_>>(), lw, c)
    };
    match shape {
        Shape::Ink(st) => st.iter().fold(Drawn::new(), |d, s| d.stroke(s.iter().map(zp).collect::<Vec<_>>(), lw, c)),
        Shape::PressureInk(st) => st.iter().fold(Drawn::new(), |d, s| d.stroke(s.iter().map(|q| zp(&[q[0], q[1]])).collect::<Vec<_>>(), lw, c)),
        Shape::Square(r) => closed(vec![zp(&[r[0], r[1]]), zp(&[r[2], r[1]]), zp(&[r[2], r[3]]), zp(&[r[0], r[3]])]),
        // 64 sides: smooth at any zoom a drawing is made at.
        Shape::Circle(r) => {
            let (c, h) = ([(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], [(r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0]);
            closed((0..64).map(|i| (i as f64 * std::f64::consts::TAU / 64.0).sin_cos()).map(|(sn, cs)| zp(&[c[0] + h[0] * cs, c[1] + h[1] * sn])).collect())
        }
        Shape::Polygon(pts) => closed(pts.iter().map(zp).collect()),
        Shape::Arrow(a, b) => arrow(zp(a), zp(b), lw, (m.width as f32 * 4.0).max(8.0) * z, c),
        Shape::Line { from, to, .. } => Drawn::new().line(zp(from), zp(to), lw, LineCap::Round, c),
        _ => Drawn::new(),
    }
}

/// What `preview` draws as the file will: solid lines, opaque, uniform width, a line with no endings.
fn previewable(m: &Markup) -> bool {
    let shape = match &m.shape {
        Shape::Line { start_end, end_end, .. } => *start_end == annots::LineEnding::None && *end_end == annots::LineEnding::None,
        s => matches!(s, Shape::Ink(_) | Shape::Square(_) | Shape::Circle(_) | Shape::Polygon(_) | Shape::Arrow(..)),
    };
    shape && m.dash.is_empty() && m.opacity >= 1.0
}

/// `to` written over drawing `a` on `page`, and shown as it now is until the page is drawn anew
/// (`Linger`).
fn apply_drawn(s: &mut App, page: usize, a: &annots::PageAnnot, to: Markup) {
    let before = s.tab().and_then(|t| t.doc.as_ref().map(|d| d.id()));
    let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
    let under = super::text_box::under(s, page, a.annot, a.rect, z);
    if super::apply(s, Op::EditMarkup { page, annot: a.annot, markup: to.clone(), date: annots::stamp().1 }).is_some()
        && s.tab().and_then(|t| t.doc.as_ref().map(|d| d.id())) != before
    {
        linger(s, page, to, under);
    }
}

/// The edit just made shows `m` on `page` until the page is drawn anew, over `under` (`Linger`).
fn linger(s: &mut App, page: usize, m: Markup, under: Option<std::rc::Rc<super::text_box::Under>>) {
    s.edit.mk.linger = s.tab().filter(|_| previewable(&m)).and_then(|t| {
        let doc = t.doc.as_ref()?;
        Some(Linger { tab: t.id, page, doc: doc.id(), layers: doc.layer_generation(), z: t.view.layout.zoom, theme: t.view.page_theme, markup: m, under })
    });
}

/// Scrolls the selection's last line into view, as a form field's is, and gives the window point
/// under its start: where the selection's menu opens from the keyboard (`chrome::selection_menu`).
pub fn reveal_selection(s: &mut App) -> Option<(f32, f32)> {
    let (p, r) = selection_rects(s).pop().and_then(|(p, rects)| rects.last().map(|r| (p, *r)))?;
    let (viewport, scale, canvas) = (s.viewport, s.scale, s.canvas_at);
    let tab = s.tab_mut()?;
    let l = &tab.view.layout;
    if p >= l.len() {
        return None;
    }
    let z = l.zoom;
    let (top, bottom) = (l.tops[p] + r[1] as f32 * z, l.tops[p] + r[3] as f32 * z);
    if top < tab.view.scroll[1] || bottom > tab.view.scroll[1] + viewport[1] {
        tab.view.scroll[1] = top - viewport[1] * 0.35;
    }
    let x0 = l.lefts[p] + r[0] as f32 * z;
    if x0 < tab.view.scroll[0] || x0 > tab.view.scroll[0] + viewport[0] {
        tab.view.scroll[0] = x0 - viewport[0] * 0.1;
    }
    tab.view.apply_scroll(viewport, scale);
    let (page, scroll) = (tab.view.layout.page_rect(p), tab.view.scroll);
    let at = (canvas[0] + page.x0 + r[0] as f32 * z - scroll[0], canvas[1] + page.y0 + r[3] as f32 * z - scroll[1] + 4.0);
    crate::tiles::sync(s);
    Some(at)
}

/// Whether the toolbar shows tool `id` as on.
pub fn pressed(s: &App, id: &str) -> bool {
    let t = s.edit.mk.tool;
    match id {
        "highlight" => t.marks() && t == s.edit.mk.mark,
        "underline" => t == Tool::Underline,
        "strike-through" => t == Tool::StrikeOut,
        "note" => t == Tool::Note,
        "text-box" => t == Tool::TextBox,
        "draw" => t.draws(),
        "redact" => t == Tool::Redact,
        "edit-text" => t == Tool::Text,
        "sign" => super::sign::placing(s),
        _ => false,
    }
}
