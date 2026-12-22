use super::*;
use reader_export::{Block, Pass, Span as FlowSpan, plain};

pub(crate) struct ReadingPage {
    id: u64,
    pub(crate) page: usize,
    blocks: Vec<reader_export::FlowBlock>,
    pass: Option<Pass>,
}

impl MobileView {
    pub(crate) fn prepare_reading(&mut self) -> bool {
        if !self.reading {
            return false;
        }
        let Some(doc) = &self.doc else {
            return false;
        };
        let page = self.page();
        if self.flow.as_ref().is_some_and(|f| f.id == doc.id() && f.page == page) {
            return false;
        }
        let cancel = reader_core::CancelToken::new();
        // Sampling reads a spread of pages to learn headings and body size.
        // Reuse it across page turns; edits and layer changes clear the flow.
        let pass = self.flow.take().filter(|f| f.id == doc.id()).and_then(|f| f.pass).or_else(|| Pass::sample(doc, &cancel).ok());
        let blocks = pass.as_ref().and_then(|p| reader_export::flow(doc, &[page], p, &cancel).ok()).map(|f| f.blocks).unwrap_or_default();
        self.flow = Some(ReadingPage { id: doc.id(), page, blocks, pass });
        true
    }
}
impl<H: Host> Ui<'_, H> {
    pub(super) fn read(&self, doc: &Document) -> El {
        let s = self.s;
        let em = s.font_size;
        // Auto follows the app's appearance; Light and Sepia stay light, Dark stays dark.
        let dark = s.paper == 2 || (s.paper == 3 && s.dark);
        let c = &kit(dark).c;
        let (bg, fg, muted, code_bg) = if s.paper == 1 {
            let hex = |h: &str, fallback: Color| rune::color::hex(h).unwrap_or(fallback);
            (hex("#f6eedb", c.bg_base), hex("#3c2f1d", c.text_base), hex("#6b5a40", c.text_muted), hex("#ece2c8", c.layer_01))
        } else {
            (c.bg_base, c.text_base, c.text_muted, c.layer_01)
        };
        let mut font = TextStyle::new(em, 400.);
        font.family = if s.serif { reader_view_core::SERIF } else { rune::Family::Sans };
        font.line_height = (em * 1.55).round();
        let sans = |font_size: f32, weight: f32| {
            let mut f = TextStyle::new(font_size, weight);
            f.family = rune::Family::Sans;
            f.line_height = (font_size * 1.25).round();
            f
        };
        let [w, h] = s.viewport;
        let toolbar = if s.viewport[1] < 440. { 48. } else { 56. };
        let tabs = if s.horizontal_tabs() { 48. } else { 0. };
        let top_pad = s.view_insets()[0] + if s.chrome { toolbar + tabs } else { 12. };
        let bottom_pad = if s.chrome { 80. + s.view_insets()[2] } else { 24. + s.view_insets()[2] };
        let mut page = col()
            .key(format!("reflow-{}", s.page()))
            .size(w, h)
            .scroll(ScrollSpec::default())
            .fill(bg)
            .role("document")
            .label(t::reading_mode().to_string())
            .on_background_press(|h: &mut H| {
                let s = h.mobile();
                s.chrome = !s.chrome;
            })
            .child(el().h(top_pad));
        // A comfortable line: about 36 ems, at most 680 points, centred with 18 points at the sides.
        let measure = (em * 36.).min(680.).round().max(1.);
        let width = (w - s.view_insets()[1] - s.view_insets()[3] - 36.).clamp(1., measure);
        let mut content = col().w(width).max_w(width).shrink().min_w(0.);
        let mut empty = true;
        if let Some(ReadingPage { id, page: p, blocks, .. }) = &s.flow
            && *id == doc.id()
            && *p == s.page()
        {
            for item in blocks {
                let mut mt = 0.;
                let mut mb = em * 0.6;
                let mut child = match &item.block {
                    Block::Page { .. } => continue,
                    Block::Title(v) => {
                        if blank(v) {
                            continue;
                        }
                        mt = em * 0.2;
                        mb = em * 0.5;
                        inline(v, sans(em * 1.45, 650.), fg, code_bg).w_full()
                    }
                    Block::Heading { level, text: v } => {
                        if blank(v) {
                            continue;
                        }
                        let scale = match *level {
                            1 => 1.3,
                            2 => 1.18,
                            _ => 1.08,
                        };
                        mt = em * 0.9;
                        mb = em * 0.35;
                        inline(v, sans((em * scale).round(), 650.), fg, code_bg).w_full()
                    }
                    Block::Para(v) => {
                        if blank(v) {
                            continue;
                        }
                        inline(v, font, fg, code_bg).w_full()
                    }
                    Block::Caption(v) => {
                        if blank(v) {
                            continue;
                        }
                        let mut f = sans((em * 0.85).round(), 400.);
                        f.italic = true;
                        mb = em * 0.9;
                        inline(v, f, muted, code_bg).w_full()
                    }
                    Block::Footnote { mark, text: v, .. } => {
                        if mark.trim().is_empty() && blank(v) {
                            continue;
                        }
                        let words = format!("{mark} {}", plain(v));
                        let mut f = font;
                        f.size = (em * 0.85).round();
                        f.line_height = (f.size * 1.45).round();
                        mb = em * 0.45;
                        text(words).font(f).color(muted).w_full().wrap_anywhere()
                    }
                    Block::Code(lines) => {
                        if lines.iter().all(|l| l.trim().is_empty()) {
                            continue;
                        }
                        let mut f = TextStyle::new((em * 0.82).round(), 400.);
                        f.family = rune::Family::SystemMono;
                        f.line_height = (f.size * 1.45).round();
                        mb = em * 0.7;
                        col().w_full().px(8.).py(6.).radius(5.).fill(code_bg).child(text(lines.join("\n")).font(f).color(fg).w_full().wrap_anywhere())
                    }
                    Block::List { ordered, items } => {
                        if items.iter().all(|(_, _, v)| blank(v)) {
                            continue;
                        }
                        let mut list = col().w_full().gap(2.);
                        for (k, (depth, number, spans)) in items.iter().enumerate() {
                            let marker =
                                if *ordered { number.map(|n| format!("{n}.")).unwrap_or_else(|| format!("{}.", k + 1)) } else { "•".to_string() };
                            let words = inline(spans, font, fg, code_bg).grow(1.).shrink().min_w(0.);
                            list = list.child(
                                row()
                                    .w_full()
                                    .gap(6.)
                                    .pl(*depth as f32 * em * 1.2)
                                    .child(text(marker).font(font).color(muted).w((em * 1.4).round()))
                                    .child(words),
                            );
                        }
                        mb = em * 0.6;
                        list
                    }
                    Block::Table { rows, .. } => {
                        if rows.iter().all(|r| r.iter().all(|cell| cell.trim().is_empty())) {
                            continue;
                        }
                        let f = sans((em * 0.8).round(), 400.);
                        let mut table = col().w_full().gap(2.);
                        for r in rows {
                            if r.iter().any(|cell| !cell.trim().is_empty()) {
                                table = table.child(text(r.join("  ")).font(f).color(fg).w_full().wrap_anywhere());
                            }
                        }
                        mb = em * 0.8;
                        table
                    }
                    Block::Figure { alt, .. } => {
                        if alt.trim().is_empty() || alt.trim() == "Figure" {
                            continue;
                        }
                        let mut f = sans((em * 0.85).round(), 400.);
                        f.italic = true;
                        mb = em * 0.8;
                        text(alt.clone()).font(f).color(muted).w_full().wrap()
                    }
                };
                child = child.mt(mt).mb(mb);
                content = content.child(child);
                empty = false;
            }
        }
        if empty {
            let words = doc.text_page(s.page()).map(|p| p.text()).unwrap_or_default();
            if words.trim().is_empty() {
                content = content.child(row().w_full().justify_center().py(24.).child(self.primary(t::ocr_web_find(), |s| s.show(Some(Sheet::Ocr)))));
            } else {
                content = content.child(text(words).font(font).color(fg).w_full().wrap_anywhere());
            }
        }
        page = page.child(row().w_full().justify_center().min_w(0.).child(content)).child(el().h(bottom_pad));
        page
    }
}

// Checked on every view rebuild; avoid allocating the block's whole text just to see it is blank.
fn blank(spans: &[FlowSpan]) -> bool {
    spans.iter().all(|sp| sp.text.trim().is_empty())
}

/// Inline spans as Rune text: weight, italic, code and superscripts kept; long unbroken runs wrap.
fn inline(spans: &[FlowSpan], font: TextStyle, ink: Color, code_bg: Color) -> El {
    let mut s = String::with_capacity(spans.iter().map(|sp| sp.text.len()).sum());
    let mut styled = Vec::new();
    for sp in spans {
        let a = s.len();
        s.push_str(&sp.text);
        let b = s.len();
        if a == b {
            continue;
        }
        let mut st = rune::Span::new(a, b);
        if sp.bold || sp.note.is_some() {
            st = st.weight(650.);
        }
        if sp.italic && !sp.sup && sp.note.is_none() {
            st = st.italic();
        }
        if sp.code {
            st = st.mono().bg(code_bg, 2.);
        }
        if sp.sup {
            st = st.size(font.size * 0.72);
        }
        styled.push(st);
    }
    let e = text(s).font(font).color(ink).wrap_anywhere();
    if styled.is_empty() { e } else { e.spans(styled) }
}
