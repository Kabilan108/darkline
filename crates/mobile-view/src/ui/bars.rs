use super::*;

pub(super) static PAGES: Icon = Icon {
    name: "mobile-pages",
    view: 16.,
    body: r#"<path d="M2 2h5v5H2zM9 2h5v5H9zM2 9h5v5H2zM9 9h5v5H9z" fill="none" stroke="currentColor" stroke-linejoin="round"/>"#,
};

type DockAction = (&'static str, &'static Icon, fn(&mut MobileView));

fn tools() -> [DockAction; 5] {
    [
        (t::pages(), &PAGES, |s| s.show(Some(Sheet::Pages))),
        (t::mobile_highlight(), &icons::HIGHLIGHT, |s| s.select_tool(Tool::Highlight)),
        (t::mobile_draw(), &icons::INK, |s| s.select_tool(Tool::Ink)),
        (t::mobile_sign(), &icons::SIGN, MobileView::sign),
        (t::mobile_add(), &ic::PLUS, |s| s.show(Some(Sheet::Tools))),
    ]
}

impl<H: Host> Ui<'_, H> {
    pub(super) fn top_bar(&self, wide: bool, inline_pages: bool) -> El {
        let s = self.s;
        let k = self.k;
        let [w, h] = s.viewport;
        let [top, right, _, left] = s.view_insets();
        let mut bar = row()
            .absolute(0., 0.)
            .size(w, top + if h < 440. { 48. } else { 56. })
            .pt(top)
            .pl(left)
            .pr(right)
            .fill(k.c.bg_base)
            .center_y()
            .child(self.glyph(t::back(), &ic::ARROW_LEFT, MobileView::back).key("mobile-back"))
            .child(text(s.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).shrink().min_w(0.).truncate_middle());
        if s.dirty() {
            bar = bar.child(el().w(5.)).child(el().size(7., 7.).radius(3.5).fill(k.c.bg_accent));
        }
        if s.field.is_some() {
            return bar.key("mobile-sheet").child(el().grow(1.)).child(self.word(t::done(), MobileView::finish_form_input).key("form-done"));
        }
        if matches!(s.sheet, Some(Sheet::Find | Sheet::Input)) {
            return bar;
        }
        bar = bar.child(el().grow(1.));
        if inline_pages {
            bar = bar.child(self.scrubber(s.layout.len(), (w - left - right - 560.).clamp(136., 210.)).0);
        }
        if wide && !s.reading && s.selection.is_none() && s.tool.is_none() {
            for (name, glyph, action) in tools() {
                bar = bar.child(self.glyph(name, glyph, action));
            }
        }
        if s.reading {
            bar = bar.child(self.word("Aa", |s| s.show(Some(Sheet::Read))));
        } else {
            bar = bar.child(self.glyph(t::reading_mode(), &ic::OUTLINE_TEXT, |s| s.show(Some(Sheet::Read))));
        }
        if s.edit.as_ref().is_some_and(EditDoc::can_undo) {
            bar = bar.child(self.glyph(t::undo(), &icons::UNDO, MobileView::undo));
        } else if s.edit.as_ref().is_some_and(EditDoc::can_redo) {
            bar = bar.child(self.glyph(t::redo(), &icons::REDO, MobileView::redo));
        }
        bar.child(self.glyph(t::find(), &ic::MAGNIFYING_GLASS, |s| s.show(Some(Sheet::Find))).key("mobile-find"))
            .child(self.glyph(t::mobile_more(), &ic::OUTLINE_DOTS, |s| s.show(Some(Sheet::More))).key("mobile-more"))
    }

    fn scrubber(&self, n: usize, width: f32) -> (El, f32) {
        let s = self.s;
        let k = self.k;
        let page = s.page();
        let label = t::mobile_page_of_count(page + 1, n);
        let font = k.ty.small_medium.features("'tnum' 1");
        let number =
            self.button(&label, |s| s.show(Some(Sheet::Pages))).px(12.).child(text(t::mobile_page_of(page + 1, n)).font(font).color(k.c.text_base));
        let mut pill = row().key("page-scrubber").center_y().h(48.).radius(24.).fill(k.c.bg_base).border(1., k.c.border_base).child(number);
        let mut size = rune::text::measure(&t::mobile_page_of(n, n), &[], font, None).0.ceil().max(30.) + 26.;
        if n > 1 {
            let track = (width - size - 48.).clamp(48., 152.);
            let at = track * page as f32 / (n - 1) as f32;
            size += track + 32.;
            let slider = el()
                .size(track + 32., 48.)
                .role("slider")
                .label(t::mobile_go_to_page())
                .touch_drags_at_once()
                .on_drag(move |host: &mut H, d: &mut rune::Drag, _: &mut Tx| {
                    if !d.cancelled {
                        let index = ((d.x - 8.) / track).clamp(0., 1.) * (n - 1) as f32;
                        let s = host.mobile();
                        let target = index.round() as usize;
                        if target != s.page() {
                            s.goto(target);
                        }
                    }
                })
                .child(el().absolute(8., 22.).size(track, 4.).radius(2.).fill(k.c.border_base))
                .child(el().absolute(8., 22.).size(at, 4.).radius(2.).fill(k.c.bg_accent))
                .child(el().absolute(at, 16.).size(16., 16.).radius(8.).fill(k.c.bg_accent));
            pill = pill.child(slider);
        }
        (pill.w(size), size)
    }

    pub(super) fn bars(&self, mut root: El, n: usize) -> El {
        let s = self.s;
        let k = self.k;
        let [w, h] = s.viewport;
        let [top, right, bottom, left] = s.view_insets();
        let width = w - left - right;
        let wide = width >= 680.;
        let inline_pages = width >= 720. && h < 440. && !s.reading && s.tool.is_none() && s.selection.is_none();
        root = root.child(self.top_bar(wide, inline_pages));
        let pill = |y: f32, width: f32| {
            row()
                .absolute(left + (w - left - right - width) / 2., y)
                .size(width, 56.)
                .padding(4.)
                .radius(28.)
                .fill(k.c.bg_base)
                .border(1., k.c.border_base)
                .center_y()
        };
        if s.gesture.lens().is_some() && s.selection.is_some() {
            return root;
        }
        if s.sheet.is_none()
            && !s.marking()
            && let Some([a, b]) = s.handle_points()
        {
            let y = if a.y > top + 136. { a.y - 76. } else { b.y + 60. }.clamp(top + 56., (h - 64. - bottom).max(top + 56.));
            let mut actions = pill(y, width.min(360.)).key("selection-actions");
            for (name, glyph, tool) in [
                (t::mobile_highlight(), &icons::HIGHLIGHT, Some(Tool::Highlight)),
                (t::markup_note(), &ic::COMMENT, Some(Tool::Note)),
                (t::mobile_underline(), &icons::UNDERLINE, Some(Tool::Underline)),
                (t::mobile_strike_through(), &icons::STRIKE, Some(Tool::Strikeout)),
                (t::mobile_edit_text(), &ic::PENCIL_LINE, Some(Tool::EditText)),
                (t::copy(), &ic::COPY, None),
            ] {
                actions = actions.child(self.glyph(name, glyph, move |s| if let Some(t) = tool { s.select_tool(t) } else { s.copy() }).grow(1.));
            }
            if width >= 344. {
                actions = actions.child(
                    self.button(t::mobile_colour(), |s| s.show(Some(Sheet::Colour)))
                        .w(48.)
                        .grow(1.)
                        .child(self.swatch(s.swatch(Tool::Highlight).paint(), 20.)),
                );
            }
            return root.child(actions);
        }
        let y = h - bottom - 68.;
        if s.reading {
            return root.child(
                pill(y, (width - 32.).min(400.))
                    .child(self.glyph(t::previous_page(), &ic::CHEVRON_LEFT, |s| s.goto(s.page().saturating_sub(1))))
                    .child(
                        self.button(&t::mobile_page_of_count(s.page() + 1, n), |s| s.show(Some(Sheet::Pages)))
                            .grow(1.)
                            .child(text(t::mobile_page_of(s.page() + 1, n)).font(k.ty.ui_medium.features("'tnum' 1")).color(k.c.text_base)),
                    )
                    .child(self.glyph(t::next_page(), &ic::CHEVRON_RIGHT, |s| s.goto(s.page() + 1)))
                    .child(self.primary(t::done(), MobileView::back)),
            );
        }
        if let Some(t) = s.tool {
            let mut controls = pill(y, (width - 32.).min(400.)).key("active-tool");
            if matches!(t, Tool::Highlight | Tool::Underline | Tool::Strikeout) {
                for (mark, glyph) in [(Tool::Highlight, &icons::HIGHLIGHT), (Tool::Underline, &icons::UNDERLINE), (Tool::Strikeout, &icons::STRIKE)] {
                    let active = mark == t;
                    let ink = if active { k.c.icon_accent } else { k.c.icon_base };
                    let mut button = self.button(tool_name(mark), move |s| s.select_tool(mark)).w(48.).grow(1.).child(icon(glyph, 22.).color(ink));
                    if active {
                        button = button.radius(24.).fill(k.c.bg_accent.alpha(0.14));
                    }
                    controls = controls.child(button);
                }
            } else {
                controls = controls.child(text(tool_name(t)).font(k.ty.ui_medium).color(k.c.text_base).min_w(0.).grow(1.).truncate().px(16.));
            }
            if !matches!(t, Tool::Signature | Tool::Redact | Tool::EditText) {
                controls = controls
                    .child(self.button(t::mobile_colour(), |s| s.show(Some(Sheet::Colour))).w(48.).child(self.swatch(s.swatch(t).paint(), 24.)));
            }
            return root.child(controls.child(self.primary(t::done(), MobileView::back)));
        }
        if !inline_pages {
            let (scrubber, size) = self.scrubber(n, width);
            root = root.child(scrubber.absolute(left + (width - size) / 2., if wide { y + 4. } else { y - 56. }));
        }
        if wide {
            return root;
        }
        let dock_width = (width - 32.).min(528.);
        let mut dock = pill(y - 4., dock_width).h(60.).radius(30.).key("mobile-dock");
        let actions = tools();
        let labels = actions.iter().all(|(name, _, _)| rune::text::measure(name, &[], k.ty.small, None).0.ceil() + 4. <= (dock_width - 8.) / 5.);
        for (index, (name, glyph, action)) in actions.into_iter().enumerate() {
            let mut cell = col().center().gap(3.).child(icon(glyph, 20.).color(k.c.icon_base));
            if labels {
                cell = cell.child(text(name).font(k.ty.small).color(k.c.text_base));
            }
            dock = dock.child(self.button(name, action).key(format!("mobile-dock-{index}")).size(48., 52.).grow(1.).child(cell));
        }
        root.child(dock)
    }
}
