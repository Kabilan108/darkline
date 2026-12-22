//! Reading mode's view: the column (a virtual list of the flow's blocks in a centred measure),
//! the toolbar's Page | Text and Aa, the Aa popover, a footnote's pop-up, Contents in the
//! sidebar, and the mark a switch leaves in the page view's margin.

use super::{Block, Reading, Style, Theme};
use crate::app::App;
use reader_export::{Link as FlowLink, Span as FlowSpan, TableMethod};
use reader_i18n::t;
use rune::{Color, El, Family, GrowthSpec, Link, ScrollSpec, Span, TextHighlight, TextStyle, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, Placement, Popover, ScrollBar, ScrollBarStyle, SegmentedControl};

/// The reader's colours. Auto, Light and Dark are the theme's own; Sepia is paper and ink of its
/// own (no theme has one), as iOS and Android draw it.
pub struct Ink {
    pub bg: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub line: Color,
    pub layer: Color,
    pub accent: Color,
    pub hit: Color,
    pub current: Color,
    /// The selection: the theme colour's accent (Black and white's ink or graphite), as the page
    /// view's, light enough under the text in each reading theme.
    pub selection: Color,
    pub dark: bool,
}

pub fn ink(st: &Style, app_dark: bool) -> Ink {
    let dark = match st.theme {
        Theme::Auto => app_dark,
        Theme::Light | Theme::Sepia => false,
        Theme::Dark => true,
    };
    let c = &crate::chrome::kit(dark).c;
    let mut i = Ink {
        bg: c.bg_base,
        text: c.text_base,
        muted: c.text_muted,
        faint: c.text_faint,
        line: c.border_muted,
        layer: c.layer_01,
        accent: c.text_accent,
        hit: rune_theme_opencode::scale("amber", dark, 9).alpha(0.40),
        current: rune_theme_opencode::ember(dark, 9).alpha(0.55),
        selection: c.bg_accent.alpha(if dark { 0.38 } else { 0.28 }),
        dark,
    };
    if st.theme == Theme::Sepia {
        let fallback = i.text;
        let hex = |h: &str| rune::color::hex(h).unwrap_or(fallback);
        i.bg = hex("#f6eedb");
        i.text = hex("#3c2f1d");
        i.muted = hex("#6b5a40");
        i.faint = hex("#9a8768");
        i.line = hex("#3c2f1d").alpha(0.15);
        i.layer = hex("#ece2c8");
        i.accent = hex("#9a5b16");
    }
    i
}

/// Serif, as the iOS and Android readers set it (Charter, then the platform's own book faces,
/// ending in Caladea from `reader_ops`'s bundled fonts so serif renders in the browser and on
/// desktops without any of the system faces above).
pub use reader_view_core::SERIF;

pub fn body(st: &Style) -> TextStyle {
    let mut f = TextStyle::new(st.size, 400.0);
    f.family = if st.sans { Family::Sans } else { SERIF };
    f.line_height = (st.size * 1.55).round();
    f
}

fn sans(size: f32, weight: f32) -> TextStyle {
    let mut f = TextStyle::new(size, weight);
    f.line_height = (size * 1.25).round();
    f
}

/// The measure: about 36 ems, at most 680 points, as the iOS and Android readers set it.
fn measure(st: &Style) -> f32 {
    (st.size * 36.0).min(680.0).round()
}

/// The column, in the pane where the pages were.
pub fn column(app: &App, k: &Kit, dark: bool) -> El {
    let st = super::style(app);
    if !st.sans {
        super::ensure_serif_fonts();
    }
    let i = ink(&st, dark);
    let Some(tab) = app.tab() else { return el() };
    let r = &tab.reading;
    // The column's top margin is outside its scroll viewport: a paragraph above the top one
    // isn't half in view there (nor counted in view), and the list starts where its content does.
    let pane = col().key("reading-pane").grow(1.0).w_full().min_h(0.0).pt(16.0).fill(i.bg).role("document").label(t::reading_mode().to_string())
        // Where the pages were, it sizes them as their viewport does (viewer.rs): a resize while
        // reading reaches the toolbar's fit and the pages to come back to.
        .on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
            if (r[2] - s.viewport[0]).abs() > 0.5 || (r[3] - s.viewport[1]).abs() > 0.5 {
                s.viewport = [r[2], r[3]];
                s.canvas = s.viewport;
                s.relayout();
            } else {
                tx.live_only();
            }
            s.canvas_at = [r[0], r[1]];
        });
    if r.rows.is_empty() || r.entering {
        // Read longer than the page view stays up: a loader where the column will be.
        return pane.center().child(rune_kit::Loader::new().size(16.0).color(i.faint).build(k));
    }
    // One selection through the column's text in reading order, as a web page's: a drag from a
    // paragraph through a table into the next, Shift-click, Cmd+A (commands.rs routes it here) and
    // Cmd+C (copy.rs: a blank line between paragraphs, a table's rows with tabs, and the same as
    // HTML). Cmd+A's copy is the whole document's: built on a worker the first time
    // (reading/mod.rs), the loaded windows' on the clipboard until it's in.
    let (all, all_text, wanted, rows) = (r.all.on, r.all.text.clone(), r.all.wanted.clone(), super::copy::rows(r));
    // Rune asks for the HTML right after the text, of the same selection: the text's handler keeps it.
    let html = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let html_out = html.clone();
    let list = col()
        .key("reading-rows")
        .selection_group(true)
        .selection_copy(move |sel| {
            html.replace(None);
            if all && super::copy::is_all(sel) {
                if let Some(t) = &all_text {
                    html.replace(Some(t.1.clone()));
                    return Some(t.0.clone());
                }
                wanted.store(true, std::sync::atomic::Ordering::Relaxed);
                crate::ocr::wake();
            }
            let (text, h) = super::copy::join(sel, &rows)?;
            html.replace(Some(h));
            Some(text)
        })
        .selection_copy_html(move |_| html_out.take())
        .on_selection_change(|s: &mut App, change: &rune::SelectionChange, tx: &mut Tx| {
            let Some(t) = s.tab_mut() else { return };
            t.reading.selection = change.selection().map(|sel| std::rc::Rc::new(sel.clone()));
            if change.cleared() {
                t.reading.all.on = false;
            } else {
                tx.live_only();
            }
        })

        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            r.rows.len(),
            st.size * 4.0,
            |s: &App, n| s.tab().and_then(|t| t.reading.rows.get(n)).map_or("".into(), |row| row.key.as_str().into()),
            move |s: &App, n| {
                let Some(tab) = s.tab() else { return el() };
                let Some(row) = tab.reading.rows.get(n) else { return el() };
                let st = super::style(s);
                let i = ink(&st, dark);
                // Controls in the column (a table's "As on the page", a form page's "Show on page")
                // in the reading theme's appearance: in a dark app, Light and Sepia drew them in
                // the dark theme's light ink, all but invisible on their paper.
                block(s, &tab.reading, row, &st, &i, crate::chrome::kit(i.dark)).key(row.key.clone())
            },
        )
        .virtual_rows_version((r.lo, r.hi, r.doc, (st.size.to_bits(), st.sans, st.theme as u8, dark, super::serif_gen()), r.regions.len(), r.flipped.len(), tab.search.query.clone(), r.landed.as_ref().map(|l| l.0.clone()), tab.search.current))
        .on_visible_rows(|s: &mut App, v| {
            let before = super::current_page(s);
            let Some(tab) = s.tab_mut() else { return false };
            tab.reading.visible = v;
            // The toolbar's page number follows the top paragraph.
            let changed = super::current_page(s) != before;
            if changed {
                s.goto_open = false;
            }
            changed
        });
    let colw = measure(&st);
    // While more of the document is to come below, room for a view's height under the rows: a
    // switch lands its paragraph at the top at once, without waiting for the window below, and
    // the rows put back above it can't pull it down (the scroll is never clamped).
    let room = if tab.doc.as_ref().is_some_and(|d| r.more_below(d)) { app.viewport[1].max(72.0) } else { 72.0 };
    // A right-click anywhere in it: the selection's menu (copy.rs), as the pages have theirs.
    pane.on_secondary_press(|s: &mut App, p: rune::PointerPress, _: &mut Tx| super::copy::menu(s, p.into())).child(
        col()
            .key("reading")
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            // Lines at an edge with more beyond it fade rather than cut (DESIGN.md: controls).
            .scroll_edge_fade(16.0)
            .scroll_anchor()
            .child(row().w_full().justify_center().child(col().w(colw).max_w(colw).shrink().min_w(0.0).px(18.0).pb(room).child(list)))
            .scroll_bar(k),
    )
}

/// One block as the column sets it.
fn block(s: &App, r: &Reading, rw: &super::Row, st: &Style, i: &Ink, k: &Kit) -> El {
    let em = st.size;
    let key = rw.key.clone();
    let tab = s.tab();
    let query = tab.map_or("", |t| t.search.query.as_str());
    let current = tab.and_then(|t| t.search.current).and_then(|(p, n)| super::hit_row(r, query, p, n));
    let landed = r.landed.as_ref().is_some_and(|(k, _)| *k == key);
    // A block's text is its first piece (copy.rs).
    let para = |spans: &[FlowSpan], font: TextStyle, ink: Color| inline(spans, font, ink, i, &key, &rw.text, query, current.as_ref()).key(super::copy::piece_key(&key, 0));
    let e = match &rw.block.block {
        Block::Page { page, reflows, empty } => {
            let rule = || el().h(1.0).grow(1.0).fill(i.line);
            let p = *page;
            // Pages with nothing of their own between them (a contents list that runs on over
            // them comes after their numbers): one marker, "4–6", at the last. A page with no
            // text at all keeps its own, saying so.
            let at = r.rows.iter().position(|x| x.key == rw.key);
            let bare = |j: usize| r.rows.get(j).and_then(|x| match x.block.block { Block::Page { page, reflows: true, empty: false } => Some(page), _ => None });
            if *reflows && !*empty && at.is_some_and(|i| bare(i + 1).is_some()) {
                return el().w_full().a11y_hidden();
            }
            let first = if *empty { p } else { at.map_or(p, |i| (0..i).rev().map_while(bare).last().unwrap_or(p)) };
            let number = if first < p { crate::i18n::range(first + 1, p + 1) } else { (p + 1).to_string() };
            let marker = row()
                .w_full()
                .gap(8.0)
                .center_y()
                .my(em * 0.9)
                .child(rule())
                // Its label says them: a screen reader hears "Page 3", not "Page 3, 3".
                .child(text(number).font(sans(10.0, 400.0)).color(i.faint).a11y_hidden())
                .children(empty.then(|| text(t::reading_page_no_text()).font(sans(10.0, 400.0)).color(i.faint).a11y_hidden()))
                .child(rule())
                // A heading, as the iOS and Android readers make a page's number: a screen
                // reader's way from page to page. Level 6, below the document's own: a screen
                // reader's next heading of level 2 stopped at every page between sections.
                .role("heading")
                .level(6)
                .label(if *empty { format!("{}, {}", t::page_n(p + 1), t::reading_page_no_text()) } else { t::page_n(p + 1).to_string() })
                .cursor(rune::Cursor::Pointer)
                .on_press({
                    let key = key.clone();
                    move |s: &mut App| super::show_on_page(s, &key)
                });
            if *reflows {
                marker
            } else {
                // A page that's mostly a form (the core's "reflows": false): it's read and filled
                // in as the page, Show on page a press away.
                let go = Button::new(t::reading_show_on_page().to_string()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press({
                    let key = key.clone();
                    move |s: &mut App| super::show_on_page(s, &key)
                });
                let note = row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .pl(12.0)
                    .pr(4.0)
                    .py(4.0)
                    .mb(em * 0.9)
                    .radius(6.0)
                    .fill(i.layer)
                    .child(text(t::reading_page_form()).font(sans(em * 0.8, 500.0)).color(i.text).wrap().grow(1.0).shrink().min_w(0.0))
                    .child(go.build(k));
                col().w_full().child(marker).child(note)
            }
        }
        // The title is the top heading, the document's at their own levels (the core's sections
        // start at 2): VoiceOver said "heading level 2" for every one.
        Block::Title(t_) => para(t_, sans(em * 1.55, 650.0), i.text).mt(em * 0.2).mb(em * 0.5).role("heading").level(1),
        Block::Heading { level, text: t_ } => {
            let size = match level {
                1 => 1.35,
                2 => 1.18,
                _ => 1.04,
            };
            para(t_, sans(em * size, 650.0), i.text).mt(em).mb(em * 0.3).role("heading").level((*level as u32).clamp(1, 6))
        }
        Block::Para(t_) => {
            // A run of short lines, as a title block's names and affiliations (attention.pdf's
            // author grid, a paragraph each in the flow): set close, as lines of one block.
            let short = |row: &super::Row| matches!(row.block.block, Block::Para(_)) && row.block.source.len() <= 2 && row.text.split_whitespace().count() <= 10 && !row.text.trim_end().ends_with(['.', '!', '?', ':']);
            let next_short = r.rows.iter().position(|x| x.key == rw.key).and_then(|i| r.rows.get(i + 1)).is_some_and(short);
            para(t_, body(st), i.text).mb(if short(rw) && next_short { em * 0.2 } else { em * 0.7 })
        }
        Block::Caption(t_) => {
            // A caption in a run of tiles is drawn there.
            if rw.at == super::images::At::Inside {
                return el().w_full().a11y_hidden();
            }
            // 0.85 of the text, as on iOS and Android.
            let mut f = sans(em * 0.85, 400.0);
            f.italic = true;
            // A picture's own caption under it: centred under one narrower than the column, as
            // wide as it (Cairo's names under their mosques sat at the column's far edge).
            let n = r.rows.iter().position(|x| x.key == rw.key);
            let picture = n.and_then(|n| n.checked_sub(1)).filter(|&p| matches!(r.rows[p].block.block, Block::Figure { .. }) && r.rows[p].at == super::images::At::Alone);
            match picture.map(|p| sized(r, &r.rows[p], st).0).filter(|&w| w > 0.0 && w < measure(st) - 37.0) {
                Some(w) => row().w_full().justify_center().mb(em).child(para(t_, f, i.muted).align(rune::Align::Center).w(w).shrink().min_w(0.0)),
                None => para(t_, f, i.muted).mb(em),
            }
        }
        Block::Footnote { mark, text: t_, n, .. } => {
            let f = sans(em * 0.78, 400.0);
            row()
                .w_full()
                .gap(6.0)
                .mb(em * 0.6)
                .child(el().w(2.0).h_full().fill(i.line).a11y_hidden())
                .child(text(mark.clone()).font(sans(em * 0.78, 650.0)).color(i.accent).a11y_hidden())
                .child(para(t_, f, i.muted).grow(1.0).shrink().min_w(0.0))
                // A note named as its mark's link reads, "Footnote 4" (the mark drawn, not read: a
                // bare number before the note).
                .role("note")
                .label(t::reading_footnote(mark.trim().to_string()))
                .key(format!("fn{n}"))
        }
        Block::List { ordered, items } => {
            // A contents page's entries as the flow gives them (a title, " … ", its page number,
            // both linked): the title, its number at the right in even figures, no bullet; a
            // press goes there.
            let mut c = col().w_full().gap(em * 0.15).mb(em * 0.7).role("list");
            // Its pieces: an item each, a contents entry two (its title and number).
            let mut piece = 0;
            // Each item's place in the list's text (an item a line), where the search's hits are.
            let mut off = 0;
            for (n, (depth, number, t_)) in items.iter().enumerate() {
                let words = super::plain(&Block::Para(t_.clone()));
                let at = off;
                off += words.len() + 1;
                if let Some((title, num, p, top)) = reader_export::contents_entry(t_) {
                    piece += 2;
                    let go = move |s: &mut App| crate::nav::jump(s, move |s| super::go(s, p, top));
                    c = c.child(
                        row()
                            .w_full()
                            .pl(*depth as f32 * em * 1.1)
                            .gap(em * 0.6)
                            .cursor(rune::Cursor::Pointer)
                            .on_press(go)
                            .child(text(title).font(body(st)).color(i.text).wrap_anywhere().selectable(true).selection_color(i.selection).key(super::copy::piece_key(&key, piece - 2)).grow(1.0).shrink().min_w(0.0))
                            .child(text(num).font(body(st).features("'tnum' 1")).color(i.muted).selectable(true).selection_color(i.selection).key(super::copy::piece_key(&key, piece - 1)))
                            .role("listitem")
                            .key(format!("li{n}")),
                    );
                    continue;
                }
                let marker = match (ordered, number) {
                    (true, Some(m)) => format!("{m}."),
                    _ => "•".to_string(),
                };
                // The search's hits in it, as in a paragraph (they weren't shown in a list).
                let hits: Vec<TextHighlight> = super::matches(&words, query)
                    .into_iter()
                    .map(|m| {
                        let cur = current.as_ref().is_some_and(|(k, c)| *k == key && c.start == m.start + at && c.end == m.end + at);
                        let h = TextHighlight::new(m, if cur { i.current } else { i.hit });
                        if cur { h.key("hit") } else { h }
                    })
                    .collect();
                // Its marker isn't selectable: a copy that takes the item whole puts it back.
                let item = text(words).font(body(st)).color(i.text).wrap_anywhere().selectable(true).selection_color(i.selection).text_highlights(hits).key(super::copy::piece_key(&key, piece)).grow(1.0).shrink().min_w(0.0);
                piece += 1;
                // A bullet says nothing the list item doesn't (a screen reader read "bullet" before
                // each); a number does.
                let bullet = marker == "•";
                let marker = text(marker).font(body(st)).color(i.muted).min_w(em);
                c = c.child(row().pl(*depth as f32 * em * 1.1).gap(em * 0.4).child(if bullet { marker.a11y_hidden() } else { marker }).child(item).role("listitem").key(format!("li{n}")));
            }
            c
        }
        Block::Code(lines) => {
            let mut f = TextStyle::new(em * 0.82, 400.0);
            f.family = Family::SystemMono;
            f.line_height = (em * 0.82 * 1.45).round();
            col().w_full().mb(em * 0.7).px(8.0).py(6.0).radius(5.0).fill(i.layer).child(text(lines.join("\n")).font(f).color(i.text).wrap_anywhere().selectable(true).selection_color(i.selection).key(super::copy::piece_key(&key, 0)))
        }
        Block::Figure { .. } => match (&rw.at, r.rows.iter().position(|x| x.key == rw.key)) {
            // Figures with no words between them (the core's runs): tiles side by side, at the first.
            (super::images::At::First(run), Some(n)) => {
                let run = run.at(n);
                let caption = |c: usize| match &r.rows[c].block.block {
                    Block::Caption(t_) => {
                        let mut f = sans(em * 0.85, 400.0);
                        f.italic = true;
                        // As wide as its tile or the run, so its words start at their own side
                        // (an Arabic run's shared caption sat at the left).
                        Some(inline(t_, f, i.muted, i, &r.rows[c].key, &r.rows[c].text, query, current.as_ref()).key(super::copy::piece_key(&r.rows[c].key, 0)).w_full().dir(direction(&r.rows[c].text)))
                    }
                    _ => None,
                };
                tiles(r, &run, st, i, &caption)
            }
            (super::images::At::Inside, _) => return el().w_full().a11y_hidden(),
            _ => {
                let (w, aspect) = sized(r, rw, st);
                row().w_full().justify_center().mb(em * 0.4).child(picture(r, &key, i).w(w).shrink().min_w(0.0).aspect_ratio(aspect).label(figure_name(r, rw)).role("img"))
            }
        },
        Block::Table { rows, header_rows, method, spans, .. } => table(r, &key, rw, rows, spans, *header_rows, *method, st, i, k),
    };
    // The paragraph a switch landed on: a mark in its margin for a moment (it goes at once).
    // Every block sits in the same holder (its margins inside it, so the list measures them),
    // so the mark coming and going moves nothing.
    let mark = landed.then(|| el().key("landed").absolute(-12.0, 2.0).w(3.0).h(em * 1.2).radius(1.5).fill(i.accent).a11y_hidden());
    // Each block reads in its own text's direction (an English paper under an Arabic interface
    // stays left to right, its full stops and marks in place).
    col().w_full().dir(direction(&rw.text)).child(e.w_full()).children(mark)
}

/// A block's direction from its own text, as on iOS and Android: right to left when its first
/// strong character is Arabic or Hebrew, else left to right; numbers alone (a footnote's "3", a
/// year) too, not the window's (Direction::Auto's fallback).
pub(super) fn direction(text: &str) -> rune::Direction {
    for c in text.chars() {
        if matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) {
            return rune::Direction::Rtl;
        }
        if c.is_alphabetic() {
            return rune::Direction::Ltr;
        }
    }
    rune::Direction::Ltr
}

/// Inline spans as one text: bold, italic, code, raised marks, links (a footnote mark opens its
/// note; a page link goes there in the column; a web link opens), and the search's hits.
#[allow(clippy::too_many_arguments)]
fn inline(spans: &[FlowSpan], font: TextStyle, ink: Color, i: &Ink, key: &str, plain: &str, query: &str, current: Option<&(String, std::ops::Range<usize>)>) -> El {
    let mut s = String::new();
    let mut styled = Vec::new();
    let mut links = Vec::new();
    for sp in spans {
        let a = s.len();
        s.push_str(&sp.text);
        let b = s.len();
        if a == b {
            continue;
        }
        let mut st = Span::new(a, b);
        if sp.bold {
            st = st.weight(650.0);
        }
        if sp.italic && !sp.sup {
            st = st.italic();
        }
        if sp.code {
            st = st.mono().bg(i.layer, 2.0);
        }
        if sp.sup {
            st = st.size(font.size * 0.72);
        }
        let id = match (&sp.note, &sp.link) {
            (Some(n), _) => Some(format!("note:{n}")),
            (None, Some(FlowLink::Page(p, top))) => Some(format!("page:{p}:{}", top.unwrap_or(0.0))),
            (None, Some(FlowLink::Uri(u))) => Some(format!("uri:{u}")),
            _ => None,
        };
        if let Some(id) = id {
            st = st.color(i.accent);
            links.push(Link::new(a..b, id).label(if sp.note.is_some() { t::reading_footnote(sp.text.trim().to_string()) } else { sp.text.clone() }));
        }
        styled.push(st);
    }
    debug_assert_eq!(s, plain);
    let hits: Vec<TextHighlight> = super::matches(&s, query)
        .into_iter()
        .map(|m| {
            let cur = current.is_some_and(|(k, c)| k == key && *c == m);
            let h = TextHighlight::new(m, if cur { i.current } else { i.hit });
            if cur { h.key("hit") } else { h }
        })
        .collect();
    // A word longer than the line (a PDF's lost spaces: "infrastructureoperations,and…") breaks
    // inside rather than running past the column.
    let mut e = text(s).font(font).color(ink).wrap_anywhere().selectable(true).selection_color(i.selection).spans(styled).text_highlights(hits);
    if !links.is_empty() {
        for l in links {
            e = e.link(l);
        }
        e = e.on_link(|s: &mut App, id: &str, tx: &mut Tx| on_link(s, id, tx));
    }
    e
}

fn on_link(s: &mut App, id: &str, tx: &mut Tx) {
    if let Some(n) = id.strip_prefix("note:").and_then(|n| n.parse::<u32>().ok()) {
        let at = tx.link_rect().unwrap_or([0.0; 4]);
        if let Some(tab) = s.tab_mut() {
            tab.reading.note = Some((n, at));
        }
        s.mark_dirty();
    } else if let Some(rest) = id.strip_prefix("page:") {
        let mut it = rest.split(':');
        let page = it.next().and_then(|p| p.parse::<usize>().ok());
        let top = it.next().and_then(|t| t.parse::<f32>().ok());
        if let Some(p) = page {
            crate::nav::jump(s, |s| super::go(s, p, top));
        }
    } else if let Some(u) = id.strip_prefix("uri:") {
        // As a link on the pages: only http, https and mail, nothing disguised (open_url.rs).
        crate::open_url::open(u, s.trace);
    }
}

/// A figure's or table's page region, at the column's width: its box from its size before its
/// pixels (DESIGN.md: nothing moves as it loads). A press shows it on the page.
/// A figure's or table's width in the column and its shape: at the scale the column's text has
/// to the page's body text, as wide as the column at most (a logo, a portrait or a small table at
/// its size beside the words, not blown up to the column's width: an invoice's 150-point logo, a
/// slide's side band, a table's figures half again the text's size).
fn sized(r: &Reading, row: &super::Row, st: &Style) -> (f32, f32) {
    let Some((_, rect)) = row.block.region else { return (0.0, 1.0) };
    let room = measure(st) - 36.0;
    let w = r.pass.as_ref().and_then(|p| p.body_size()).filter(|b| *b > 1.0).map_or(room, |b| (rect.width() * st.size / b).min(room));
    (w, rect.width().max(1.0) / rect.height().max(1.0))
}

/// "Figure, page 3", as on every platform; its alt text too only when no caption shows under it
/// (past the figures beside it, as Figure 2's two halves share one): else a screen reader heard
/// the caption twice.
fn figure_name(r: &Reading, rw: &super::Row) -> String {
    let page = rw.block.region.map_or(0, |(p, _)| p) + 1;
    let alt = match &rw.block.block {
        Block::Figure { alt, .. } => alt.as_str(),
        _ => "",
    };
    let captioned = r.rows.iter().skip_while(|x| x.key != rw.key).skip(1).find(|x| !matches!(x.block.block, Block::Figure { .. })).is_some_and(|x| matches!(x.block.block, Block::Caption(_)));
    if captioned || alt.trim().is_empty() || alt == "Figure" { t::reading_figure_page(page).to_string() } else { format!("{}, {alt}", t::reading_figure_page(page)) }
}

/// A figure's picture: its page region drawn for the column, white till it's in (whoever places
/// it keeps its shape); a press, or Return with the keyboard on it, opens the image viewer.
fn picture(r: &Reading, key: &str, i: &Ink) -> El {
    let (k2, k3) = (key.to_string(), key.to_string());
    let mut e = el()
        .key(format!("tile-{key}"))
        .radius(4.0)
        .border(1.0, i.line)
        .fill(Color::WHITE)
        .cursor(rune::Cursor::Pointer)
        .focusable(true)
        .on_press(move |s: &mut App, tx: &mut Tx| super::images::open(s, &k2, tx))
        .on_key(move |s: &mut App, e: &rune::KeyEvent, tx: &mut Tx| {
            let open = e.key == rune::Key::Enter;
            if open {
                super::images::open(s, &k3, tx);
            }
            open
        })
        .help(t::reading_open_image().to_string());
    if let Some(reg) = r.regions.get(key) {
        e = e.pixels(&reg.px);
        if i.dark {
            e = e.opacity(0.92);
        }
    }
    e
}

/// A tile's name: "Figure, page 4" and what's said of it, as the viewer reads it and as the phones
/// name theirs: its own caption, else the run's shared one (neither read again after it), else its
/// alt text, never the core's placeholder, "Figure".
fn tile_name(r: &Reading, rw: &super::Row, caption: Option<usize>) -> String {
    let page = t::reading_figure_page(rw.block.region.map_or(0, |(p, _)| p) + 1).to_string();
    let said = caption.and_then(|c| match &r.rows[c].block.block {
        Block::Caption(t) => Some(reader_export::plain(t)),
        _ => None,
    });
    let alt = match &rw.block.block {
        Block::Figure { alt, .. } if !alt.trim().is_empty() && alt != "Figure" => Some(alt.clone()),
        _ => None,
    };
    match said.or(alt) {
        Some(s) => format!("{page}, {s}"),
        None => page,
    }
}

/// A run of figures as rows of tiles across the column (`reader_export::justify`): each keeps its shape
/// in a row about nine lines tall, right to left where the document reads so; a figure's own
/// caption under it, a shared one under them all, each said in its tiles' names (`tile_name`).
fn tiles(r: &Reading, run: &super::images::Run, st: &Style, i: &Ink, caption: &dyn Fn(usize) -> Option<El>) -> El {
    let em = st.size;
    let shape = |f: usize| r.rows[f].block.region.map_or(1.0, |(_, b)| b.width().max(1.0) / b.height().max(1.0));
    let aspects: Vec<f32> = run.figures.iter().map(|&(f, _)| shape(f)).collect();
    let (width, height, gap) = (measure(st) - 36.0, (em * 9.0).round(), 6.0);
    let dir = if run.rtl { rune::Direction::Rtl } else { rune::Direction::Ltr };
    let mut out = col().w_full().gap(gap).mb(em * 0.6);
    for (range, fills) in reader_export::justify(&aspects, width, height, gap) {
        // A row that doesn't fill: as tall as its tallest figure would be alone (never smaller
        // than that, nor wider than the column), at least the row's height.
        let alone = range.clone().map(|n| sized(r, &r.rows[run.figures[n].0], st)).map(|(w, a)| w / a).fold(height, f32::max);
        let most = (width - gap * range.len().saturating_sub(1) as f32) / range.clone().map(|n| aspects[n]).sum::<f32>().max(1e-3);
        let tall = alone.min(most);
        let mut line = row().w_full().gap(gap).dir(dir);
        for n in range {
            let (f, own) = run.figures[n];
            let (a, rw) = (aspects[n], &r.rows[f]);
            // Filling the row, each as wide as its shape's share; else as wide as it is that tall.
            let cell = if fills { col().w(0.0).grow(a).min_w(0.0) } else { col().w(a * tall).shrink().min_w(0.0) };
            let name = tile_name(r, rw, own.or(run.shared));
            line = line.child(cell.gap(4.0).child(picture(r, &rw.key, i).w_full().aspect_ratio(a).label(name).role("img")).children(own.and_then(caption).map(El::a11y_hidden)));
        }
        out = out.child(line);
    }
    out.children(run.shared.and_then(caption).map(El::a11y_hidden))
}

fn region(r: &Reading, key: &str, row: &super::Row, st: &Style, i: &Ink) -> El {
    if row.block.region.is_none() {
        return el();
    }
    let (w, aspect) = sized(r, row, st);
    let k2 = key.to_string();
    let mut e = el().w(w).shrink().min_w(0.0).aspect_ratio(aspect).radius(4.0).border(1.0, i.line).fill(Color::WHITE).cursor(rune::Cursor::Pointer).on_press(move |s: &mut App| super::show_on_page(s, &k2)).help(t::reading_show_on_page().to_string());
    if let Some(reg) = r.regions.get(key) {
        e = e.pixels(&reg.px);
        if i.dark {
            // Paper is white: a touch dimmer in the dark, as the pages are.
            e = e.opacity(0.92);
        }
    }
    e
}

/// A table: ruled ones as text (they read well), unruled ones as their page region (the cells
/// a guess), each with the other way a press away.
#[allow(clippy::too_many_arguments)]
fn table(r: &Reading, key: &str, row_: &super::Row, rows: &[Vec<String>], spans: &[reader_export::CellSpan], header: usize, method: TableMethod, st: &Style, i: &Ink, k: &Kit) -> El {
    let ruled = matches!(method, TableMethod::Lattice | TableMethod::Hybrid);
    let as_text = ruled != r.flipped.contains(key);
    let page = row_.block.region.map_or(0, |(p, _)| p) + 1;
    // Cells at 0.8 of the text, 5 points above and below and 12 at the end, as on iOS and Android.
    let f = sans(st.size * 0.8, 400.0);
    let shown = if as_text || row_.block.region.is_none() {
        // The columns that hold something, each at least as wide as its longest word and a share
        // of the rest by how much it holds: at a fixed 120 points the W-9's long first column
        // was a strip of one word a line while the empty ones beside it kept their room. One
        // grid: a merged cell takes its columns and rows together (a form's header over several
        // no longer widens the first, a tall one shares its height among its rows, as on iOS),
        // the cells it covers aren't drawn, and each cell rules its own foot.
        // A cell's longest unbreakable run as measured (CSS's min-content, in the header's weight
        // so a header fits too), not guessed at 0.62 em a character: Table 3's "2048" came out a
        // hair over its guess and broke as "204 / 8".
        let mut bold = f;
        bold.weight = 650.0;
        let word = |c: &str| rune::text::content_widths(c, &[], bold).0.ceil().clamp(28.0, 160.0) + 12.0;
        let g = super::grid::lay(rows, spans, &word);
        let least_all: f32 = g.least.iter().sum();
        let tracks: Vec<rune::GridTrack> = g.least.iter().zip(&g.share).map(|(&min, &share)| rune::GridTrack::new(min, share)).collect();
        // In the block's direction: the flow gives a right-to-left table's columns in reading
        // order, its first the page's rightmost, set at the right as on iOS and Android (laid
        // left to right, Cairo's tables read backwards); each cell's words in their own.
        let mut grid = col().role("table").label(t::reading_table_page(page).to_string()).grid_columns(&tracks).row_count(rows.len()).column_count(g.kept.len());
        // The cells that hold something are the block's pieces, in this order (copy.rs).
        let mut piece = 0;
        for c in &g.cells {
            let mut cf = f;
            if c.row < header {
                cf.weight = 650.0;
            }
            let mut words = text(c.text.clone()).font(cf).color(i.text).wrap_anywhere().min_w(0.0).dir(direction(&c.text));
            if !c.text.is_empty() {
                words = words.selectable(true).selection_color(i.selection).key(super::copy::piece_key(key, piece));
                piece += 1;
            }
            // A label over several rows sits in their middle, as the page sets it (attention.pdf's
            // Table 3: "(A)" beside its four rows, not atop them with blank rows under it).
            let cell = if c.rows > 1 { col().justify_center().child(words) } else { words }.min_w(0.0).pr(12.0).py(5.0).border_sides([0.0, 0.0, 1.0, 0.0], i.line);
            grid = grid.child(cell.grid_place(c.at, c.cols, c.row, c.rows).role(if c.row < header { "columnheader" } else { "cell" }).row_index(c.row + 1).column_index(c.at + 1).row_span(c.rows).column_span(c.cols));
        }
        // Sideways only when the columns' least widths don't fit: in a scroller the grid had only
        // those, the words broken ("Invoice Summa ry") with the column's room beside them.
        if least_all <= measure(st) - 36.0 {
            grid.w_full()
        } else {
            // A bar under it, always showing, says it scrolls sideways: the columns past the edge
            // were simply missing (Table 3 showed 5 of its 13).
            col().w_full().scroll_x().pb(8.0).child(grid.w(least_all)).scroll_bar_styled(ScrollBarStyle::native(i.faint, i.muted).horizontal().always_visible())
        }
    } else {
        row().w_full().justify_center().child(region(r, key, row_, st, i).label(t::reading_table_page(page).to_string()).role("img"))
    };
    let link = |words: &str, f2: fn(&mut App, &str), key: String| Button::new(words.to_string()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(move |s: &mut App| f2(s, &key)).build(k);
    // The way to show it, as the phones have it: in the interface's direction, not the document's.
    let note = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .dir(crate::i18n::direction())
        .children(row_.block.region.is_some().then(|| link(if as_text { t::reading_as_on_page() } else { t::reading_as_text() }, flip, key.to_string())))
        .child(link(t::reading_show_on_page(), super::show_on_page, key.to_string()));
    col().w_full().gap(4.0).mb(st.size * 0.9).child(shown).child(note)
}

fn flip(s: &mut App, key: &str) {
    if let Some(tab) = s.tab_mut() {
        let f = &mut tab.reading.flipped;
        if !f.remove(key) {
            f.insert(key.to_string());
        }
    }
    s.mark_dirty();
}

// ---- The toolbar ----

/// Page | Text, the middle of the toolbar.
/// Reading mode's icon: a page of text lines (Safari's Reader, SF Symbols' doc.plaintext), in
/// the toolbar icons' 16 pt stroke style.
pub static READER: rune::Icon = rune::Icon { name: "reader", view: 16.0, body: r#"<path d="M3.5 2.5H12.5V13.5H3.5V2.5ZM5.5 5.5H10.5M5.5 8H10.5M5.5 10.5H8.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };

/// Reading mode's toolbar button, built as a tool's is (its size, padding, radius, words when
/// the tools have theirs): on while reading, in an active tool's pressed fill.
pub fn toggle(s: &App, k: &Kit, labels: bool) -> El {
    let on = super::active(s);
    let keys = crate::keymap::label("reading-mode");
    let press = |s: &mut App| crate::nav::jump(s, super::toggle);
    let k = if on { crate::chrome::toolbar_on_kit(k.dark, s.large_icons) } else { k };
    let b = if labels {
        Button::new(t::reading_read()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large).icon(&READER).pressed(on).help(t::reading_mode()).shortcut(keys).on_press(press).build(k)
    } else {
        IconButton::new(&READER).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).pressed(on).help(t::reading_mode()).shortcut(keys).on_press(press).build(k)
    };
    // Read ahead once the pointer stays on it (not passing over it), or when it has the
    // keyboard's focus.
    b.key("reading-toggle")
        .preserve_focus_on_press(true)
        .on_hover_change(|s: &mut App, inside: bool, tx: &mut Tx| {
            if let Some(t) = s.tab_mut() {
                t.reading.ahead = inside.then(rune::time::Instant::now);
            }
            if inside {
                tx.wake_after(super::AHEAD);
            }
        })
        .on_focus_change(|s: &mut App, focused: bool, _tx: &mut Tx| {
            if focused {
                super::prefetch(s);
            }
        })
}

/// Aa: the text's size, face and theme.
fn aa(s: &App, k: &Kit) -> Popover {
    let trigger = IconButton::new(&AA)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .help(t::reading_text_and_theme())
        .expanded(s.aa_open)
        .on_press(|s: &mut App, tx: &mut Tx| {
            s.aa_open = !s.aa_open;
            // Opened from the keyboard or by a screen reader (VoiceOver's press isn't a key): focus
            // goes in. Its content is in the window's layer, last in the Tab order, so Tab from
            // here went on through the toolbar and the column.
            if s.aa_open && (tx.by_keys() || tx.assistive_technology()) {
                tx.focus("reading-smaller", true);
            }
        })
        .build(k)
        .key("reading-aa")
        .preserve_focus_on_press(true);
    Popover::new("reading-aa-pop").label(t::reading_text_and_theme()).trigger(trigger).open(s.aa_open).placement(Placement::BottomEnd).on_close(|s: &mut App| s.aa_open = false)
}

pub fn aa_button(s: &App, k: &Kit) -> El {
    aa(s, k).build(k, &mut Vec::new())
}

pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if !super::active(s) {
        return;
    }
    if s.aa_open {
        let st = super::style(s);
        let c = &k.c;
        let step = |label: &str, help: &str, f: fn(&mut App), key: &'static str, keys: String| Button::new(label.to_string()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).help(help.to_string()).shortcut(keys).on_press(f).build(k).key(key).label(help.to_string());
        let size = row()
            .gap(8.0)
            .center_y()
            .child(step("A−", t::reading_smaller(), super::smaller, "reading-smaller", crate::keymap::label("zoom-out")))
            .child(text(t::reading_points(format!("{:.0}", st.size))).font(k.ty.small.features("'tnum' 1")).color(c.text_muted).grow(1.0).align(rune::Align::Center))
            .child(step("A+", t::reading_bigger(), super::bigger, "reading-bigger", crate::keymap::label("zoom-in")));
        let faces = [t::reading_serif(), t::reading_sans()];
        let themes = [t::reading_theme_auto(), t::reading_theme_light(), t::reading_theme_sepia(), t::reading_theme_dark()];
        // As wide as the words need, from 232 points (German's "Automatisch", French's "Avec
        // empattements" were cut short), the two controls alike.
        let fits = |w: f32| SegmentedControl::new(&faces, None).width(Some(w)).labels_fit(k) && SegmentedControl::new(&themes, None).width(Some(w)).labels_fit(k);
        let w = (0..=12).map(|n| 232.0 + 16.0 * n as f32).find(|&w| fits(w)).unwrap_or(424.0);
        let face = SegmentedControl::new(&faces, Some(st.sans as usize)).width(Some(w)).label(t::reading_face().to_string()).on_pick(|s: &mut App, i, _tx: &mut Tx| super::set_sans(s, i == 1));
        let at = Theme::ALL.iter().position(|t_| *t_ == st.theme).unwrap_or(0);
        let theme = SegmentedControl::new(&themes, Some(at)).width(Some(w)).label(t::reading_theme().to_string()).on_pick(|s: &mut App, i, _tx: &mut Tx| super::set_theme(s, Theme::ALL[i.min(3)]));
        let body = col().w(w).gap(10.0).child(size).child(face.build(k)).child(theme.build(k)).on_press(|_: &mut App| {}).role("group");
        let _ = aa(s, k).padding(12.0).child(body).build(k, layer);
    }
    note(s, k, layer);
}

/// A footnote's pop-up under its mark (above it near the window's foot).
fn note(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(tab) = s.tab() else { return };
    let r = &tab.reading;
    let Some((n, at)) = r.note else { return };
    let Some(fb) = r.rows.iter().find(|row| matches!(row.block.block, Block::Footnote { n: m, .. } if m == n)) else { return };
    let Block::Footnote { mark, text: t_, .. } = &fb.block.block else { return };
    let c = &k.c;
    let w = 300.0_f32;
    // The window's frame, in window points.
    let (right, bottom) = (s.canvas_at[0] + s.canvas[0], s.canvas_at[1] + s.canvas[1]);
    let x = at[0].min(right - w - 12.0).max(12.0);
    let below = at[1] + at[3] + 6.0;
    let words = text(format!("{mark} {}", super::plain(&Block::Para(t_.clone())))).font(k.ty.small).color(c.text_base).wrap().selectable(true);
    let card = col().key("reading-note").w(w).max_h((bottom * 0.6).max(80.0)).scroll(ScrollSpec::default()).padding(10.0).radius(k.radius.md).fill(c.bg_base).border(1.0, c.border_base).role("dialog").label(t::reading_footnote(mark.clone())).child(words);
    let card = k.elevate(card, &k.elevation.floating);
    layer.push(
        el()
            .key("reading-note-scrim")
            .absolute(0.0, 0.0)
            .size(right, bottom)
            .on_press(|s: &mut App| {
                if let Some(t) = s.tab_mut() {
                    t.reading.note = None;
                }
                s.mark_dirty();
            })
            .child(card.absolute(x, if below + 120.0 < bottom { below } else { (at[1] - 126.0).max(12.0) }).on_press(|_: &mut App| {})),
    );
}

/// Aa: two letters, a big and a small (the readers' own sign for type settings).
pub static AA: rune::Icon = rune::Icon {
    name: "reading-aa",
    view: 16.0,
    body: r#"<path d="M1.5 13L5 4l3.5 9M2.8 10h4.4M10 13l2.2-6 2.3 6M10.7 11.2h3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

// ---- Contents ----

/// The sidebar in reading mode: the outline, or the headings found when there is none; an
/// entry goes to its place in the column.
pub fn contents(s: &App, k: &Kit, dark: bool) -> Option<El> {
    let tab = s.tab()?;
    if !s.sidebar || !tab.reading.on || tab.doc.is_none() {
        return None;
    }
    let n = if tab.outline.is_empty() { tab.reading.contents.as_ref().map_or(0, |c| c.len()) } else { tab.outline.len() };
    let list = rune_kit::Sidebar::new().label(t::reading_contents()).virtual_rows(
        n,
        |_: &App, i| format!("c{i}").into(),
        move |s: &App, i| {
            let Some(tab) = s.tab() else { return el() };
            let rows = if tab.outline.is_empty() { tab.reading.contents.as_deref().unwrap_or(&[]) } else { &tab.outline[..] };
            let Some(item) = rows.get(i) else { return el() };
            let (page, top) = (item.page, item.top);
            let mut r = rune_kit::SidebarRow::new(item.title.clone()).depth(item.depth.min(u8::MAX as usize) as u8).on_select(move |s: &mut App, _tx: &mut Tx| {
                if let Some(p) = page {
                    crate::nav::jump(s, |s| super::go(s, p, top));
                }
            });
            if let Some(p) = page {
                r = r.detail((p + 1).to_string());
            }
            r.build(crate::chrome::kit(dark)).key(format!("c{i}"))
        },
    );
    let note = (n == 0).then(|| {
        let words = if tab.reading.contents.is_some() { t::reading_no_headings() } else { t::reading_finding_headings() };
        text(words).font(k.ty.small).color(k.c.text_muted).wrap().w_full().px(12.0).py(8.0)
    });
    let head = text(t::reading_contents()).font(k.ty.text_xsmall_medium).color(k.c.text_muted).w_full().px(12.0).pt(12.0).pb(4.0).role("heading");
    Some(col().key("sidebar").w(crate::chrome::SIDEBAR_W).h_full().min_h(0.0).child(head).children(note).child(col().w_full().grow(1.0).min_h(0.0).child(list.build(k))))
}

// ---- The page view ----

/// Back on the pages: the paragraph the column was on, marked in the margin for a moment.
pub fn page_mark(s: &App, i: usize, z: f32, _k: &Kit, e: El) -> El {
    let Some(tab) = s.tab() else { return e };
    let Some((page, r, _)) = tab.reading.page_mark else { return e };
    if page != i {
        return e;
    }
    let accent = crate::chrome::kit(false).c.text_accent;
    e.child(el().key("reading-page-mark").absolute((r[0] * z - 10.0).max(2.0), r[1] * z).w(3.0).h(((r[3] - r[1]) * z).max(12.0)).radius(1.5).fill(accent).a11y_hidden())
}
