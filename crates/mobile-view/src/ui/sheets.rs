use super::*;
use crate::{export::Format, organize::Action};
use Sheet::*;

// The shared set has chevrons down, left and right; this is its down chevron turned back up.
static CHEVRON_UP: Icon = Icon {
    name: "chevron-up",
    view: 16.0,
    body: r#"<path d="M4.5 9.5L8 6.5L11.5 9.5" stroke-linecap="round" stroke-linejoin="round" stroke="currentColor"/>"#,
};

static BOOKMARK: Icon = Icon {
    name: "page-bookmark",
    view: 16.,
    body: r#"<path d="M4 2h8v12L8 11l-4 3V2Z" stroke="currentColor" stroke-linejoin="round" fill="none"/>"#,
};
static STAMP: Icon = Icon {
    name: "stamp",
    view: 16.0,
    body: r#"<path d="M6.5 8.5V6.8C6.5 6 5.5 5.5 5.5 4C5.5 2.9 6.6 2 8 2C9.4 2 10.5 2.9 10.5 4C10.5 5.5 9.5 6 9.5 6.8V8.5M2.5 11.5V10C2.5 9.2 3.2 8.5 4 8.5H12C12.8 8.5 13.5 9.2 13.5 10V11.5H2.5ZM3.5 13.5H12.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

impl<H: Host> Ui<'_, H> {
    pub(super) fn item(&self, label: &str, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.button(label, action).w_full().child(
            row()
                .w_full()
                .center_y()
                .px(8.)
                .child(text(label.to_owned()).font(self.k.ty.ui).color(self.k.c.text_base).truncate().min_w(0.).grow(1.))
                .child(icon(&ic::CHEVRON_RIGHT, 16.).color(self.k.c.icon_muted)),
        )
    }
    fn menu_row(&self, label: &str, glyph: &'static Icon, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.menu_ink_row(label, glyph, self.k.c.text_base, self.k.c.icon_base, action)
    }
    fn danger_row(&self, label: &str, glyph: &'static Icon, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.menu_ink_row(label, glyph, self.k.c.danger.fg, self.k.c.danger.fg, action)
    }
    fn menu_ink_row(&self, label: &str, glyph: &'static Icon, text_ink: Color, icon_ink: Color, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.button(label, action).w_full().child(
            row()
                .w_full()
                .h(48.)
                .center_y()
                .px(8.)
                .gap(12.)
                .child(icon(glyph, 22.).color(icon_ink))
                .child(text(label.to_owned()).font(self.k.ty.ui).color(text_ink).truncate().min_w(0.).grow(1.)),
        )
    }
    fn switch(&self, label: &str, on: bool, action: fn(&mut MobileView, bool)) -> El {
        let mut k = self.k.clone();
        k.c.knob_on = k.c.submit_fg;
        k.c.text_faint = k.c.text_base;
        k.ty.small = k.ty.ui;
        rune_kit::Switch::new(on)
            .label(label)
            .flat()
            .control_size(rune_kit::ControlSize::Regular)
            .track_on_color(k.c.bg_icon_button_contrast)
            .on_toggle(move |host: &mut H| action(host.mobile(), !on))
            .build(&k)
            .w_full()
            .h(48.)
            .px(8.)
            .justify_between()
    }
    fn menu_rule(&self) -> El {
        el().w_full().py(8.).child(el().h(1.).w_full().fill(self.k.c.border_base))
    }
    fn find_field(&self, label: &str) -> El {
        rune::text_input(&self.s.input, self.k.ty.ui)
            .key("mobile-input")
            .label(label.to_string())
            .single_line()
            .placeholder(label.to_string(), self.k.c.text_faint)
            .h(48.)
            .py(13.)
            .px(4.)
            .grow(1.)
            .min_w(0.)
            .fill(Color::TRANSPARENT)
            .radius(24.)
            .color(self.k.c.text_base)
            .caret(self.k.c.text_base, self.k.selection())
            .on_edit(|h: &mut H| &mut h.mobile().input)
            .on_input_change(|h: &mut H, _tx: &mut Tx| {
                let s = h.mobile();
                if s.sheet == Some(Find) {
                    s.find_input();
                }
            })
    }
    fn group_name_field(&self) -> El {
        let s = self.s;
        let k = self.k;
        rune::text_input(&s.group_input, k.ty.ui)
            .key("tab-group-name-input")
            .label(t::tab_group_name().to_string())
            .placeholder(t::tab_group_name().to_string(), k.c.text_faint)
            .single_line()
            .h(48.)
            .py(13.)
            .px(14.)
            .grow(1.)
            .min_w(0.)
            .fill(k.c.layer_02)
            .radius(16.)
            .color(k.c.text_base)
            .caret(k.c.text_base, k.selection())
            .on_edit(|h: &mut H| &mut h.mobile().group_input)
            .on_submit(|h: &mut H, _: &mut Tx| h.mobile().commit_group_rename())
    }
    pub(super) fn field(&self, label: &str) -> El {
        let s = self.s;
        let k = self.k;
        rune::text_input(&s.input, k.ty.ui)
            .key("mobile-input")
            .label(label.to_string())
            .placeholder(label.to_string(), k.c.text_faint)
            .single_line().h(48.).py(13.).px(14.)
            .grow(1.).min_w(0.)
            .fill(k.c.layer_02).radius(16.)
            .color(k.c.text_base).caret(k.c.text_base, k.selection())
            .on_edit(|h: &mut H| &mut h.mobile().input)
    }
    pub(super) fn sheet(&self, root: El, sheet: Sheet) -> El {
        let s = self.s;
        let k = self.k;
        let [w, h] = s.viewport;
        let [top, right, bottom, left] = s.view_insets();
        let centered = sheet_centered(w, h);
        let width = sheet_width(w, h, s.view_insets());
        let x = left + (w - left - right - width) / 2.;
        let available = h - top - bottom;
        if sheet == Input && let Some(at) = s.field_at {
            return self.inline_form(root, s.field_rect(at));
        }
        // A landscape IME can leave a single line of usable screen. Keep the same
        // focused field, with its actions beside it rather than under the keyboard.
        if available < 186. && (sheet == Input || (sheet == Sign && s.sign.mode == 1 && s.sign.creating)) {
            let input = if sheet == Sign {
                self.sign_text_field().w(48.).grow(1.)
            } else {
                let title = s.field.as_deref().unwrap_or_else(|| s.tool.map_or(t::menu_edit(), tool_name));
                self.field(title).min_h(0.).h(48.)
            };
            let done = if sheet == Sign {
                el().h(48.)
                    .min_w(64.)
                    .center()
                    .role("button")
                    .label(t::done())
                    .child(text(t::done()).font(k.ty.ui_medium).color(k.c.text_base))
                    .on_press(|_: &mut H, tx: &mut Tx| tx.blur())
            } else {
                self.primary(t::done(), MobileView::finish_form_input)
            };
            return root.child(
                row()
                    .key("mobile-sheet")
                    .absolute(0., top)
                    .size(w, available.clamp(1., 56.))
                    .center_y()
                    .fill(k.c.bg_base)
                    .gap(4.)
                    .pl(left + 4.)
                    .pr(right + 4.)
                    .role("dialog")
                    .child(self.glyph(t::close(), &ic::CLOSE, MobileView::back))
                    .child(input)
                    .child(done),
            );
        }
        if sheet == Sign {
            return self.sign_sheet(root);
        }
        if sheet == Find {
            let find_w = (width - 16.).clamp(1., 560.);
            let find_x = left + (w - left - right - find_w) / 2.;
            let compact = available < 140.;
            let field_y = if available < 240. { top } else { top + if h < 440. { 48. } else { 56. } };
            let field = row()
                .absolute(find_x, field_y + if compact { 0. } else { 4. })
                .size(find_w, if compact { available.clamp(1., 56.) } else { 56. })
                .padding(4.)
                .radius(28.)
                .fill(k.c.bg_base)
                .border(1., k.c.border_base)
                .center_y()
                .child(el().size(44., 48.).center().child(icon(&ic::MAGNIFYING_GLASS, 20.).color(k.c.icon_muted)))
                .child(self.find_field(t::find()));
            let close = self.glyph(t::close(), &ic::CLOSE, MobileView::back);
            let steps = row()
                .center_y()
                .child(
                    text(if s.input.text.trim().is_empty() { String::new() } else { s.search.count() })
                        .font(k.ty.ui.features("'tnum' 1"))
                        .color(k.c.text_base)
                        .px(12.),
                )
                .child(self.glyph(t::previous_match(), &CHEVRON_UP, |s| s.step_hit(false)))
                .child(self.glyph(t::next_match(), &ic::CHEVRON_DOWN, |s| s.step_hit(true)));
            if compact {
                return root.child(field.child(steps).child(close));
            }
            let steps = steps.h(56.).padding(4.).radius(28.).fill(k.c.bg_base).border(1., k.c.border_base);
            return root.child(field.child(close)).child(row().absolute(find_x, h - bottom - 64.).size(find_w, 56.).justify_center().child(steps));
        }
        let close_title = t::save_changes(&s.name);
        let redaction = t::redact_confirm(1);
        let group_title = s.menu_group.and_then(|g| s.group_at(g)).map(MobileView::group_label).unwrap_or_default();
        let title = match sheet {
            Pages => t::pages(),
            Colour => t::mobile_colour(),
            Sign => t::mobile_signatures(),
            Outline => t::mobile_contents(),
            Bookmarks => t::menu_bookmarks(),
            Read => t::reading_mode(),
            Tools => t::web_markup_and_edit(),
            More => t::more_document(),
            Save => t::web_save_copy(),
            Settings => t::settings(),
            Arrange => t::web_arrange_pages(),
            Layers => t::layers(),
            Export => t::export(),
            Ocr => t::ocr_web_find(),
            Note => t::mobile_note(),
            ConfirmRedaction => redaction.as_str(),
            Input => s.field.as_deref().unwrap_or_else(|| s.tool.map_or(t::menu_edit(), tool_name)),
            Close => close_title.as_str(),
            Privacy => t::web_privacy(),
            TabMenu | TabGroups => t::tabs(),
            GroupMenu => group_title.as_str(),
            GroupColor => t::change_group_color(),
            GroupName => t::rename_tab_group(),
            Find => unreachable!(),
        };
        let two_columns = width >= 560. && available < 460. && matches!(sheet, More | Tools | Arrange);
        let mut items = Vec::new();
        let rule = |items: &mut Vec<El>| {
            if !two_columns {
                items.push(self.menu_rule());
            }
        };
        let info = |label: &str| text(label.to_owned()).font(k.ty.ui).color(k.c.text_muted).wrap().w_full().px(8.).py(12.);
        let link = |label: &str, sheet| self.item(label, move |s| s.show(Some(sheet)));
        match sheet {
            Pages => items.push(self.grid(width - 32.)),
            Outline => {
                items.push(link(t::menu_bookmarks(), Bookmarks));
                let outline = s.outline();
                if outline.is_empty() {
                    items.push(info(t::web_no_outline()));
                }
                for (title, page) in outline {
                    items.push(self.item(&title, move |s| {
                        s.goto(page);
                        s.show(None);
                    }));
                }
            }
            Bookmarks => {
                let page = s.page();
                let outline = s.outline();
                let present = outline.iter().any(|(name, index)| *index == page && *name == t::mobile_page(page + 1));
                let toggle = move |s: &mut MobileView| {
                    if let Err(e) = s.bookmark(page) {
                        s.report(e);
                    }
                };
                if !present {
                    items.push(self.menu_row(t::add_bookmark(), &BOOKMARK, toggle));
                }
                for (name, page) in outline {
                    items.push(self.item(&name, move |s| {
                        s.goto(page);
                        s.show(None);
                    }));
                }
                if present {
                    rule(&mut items);
                    items.push(self.danger_row(t::delete_bookmark(), &ic::TRASH, toggle));
                }
            }
            Read => {
                let pick = |label: &str, selected: bool, serif: bool, action: fn(&mut MobileView)| {
                    let mut f = k.ty.ui_medium;
                    f.family = if serif { reader_view_core::SERIF } else { rune::Family::Sans };
                    let mut b = self.button(label, action).grow(1.).px(12.);
                    if selected {
                        b = b.radius(24.).fill(k.c.bg_icon_button_contrast);
                    }
                    b.child(text(label.to_owned()).font(f).color(if selected { k.c.submit_fg } else { k.c.text_base }).truncate())
                };
                items.push(row().w_full().gap(8.).child(pick(t::mobile_serif(), s.serif, true, |s| s.serif = true)).child(pick(
                    t::mobile_sans(),
                    !s.serif,
                    false,
                    |s| s.serif = false,
                )));
                items.push(
                    row()
                        .w_full()
                        .center_y()
                        .child(self.glyph(t::reading_smaller(), &ic::MINUS, |s| s.font_size = (s.font_size - 2.).max(13.)))
                        .child(
                            text(format!("{} pt", s.font_size))
                                .font(k.ty.ui.features("'tnum' 1"))
                                .color(k.c.text_base)
                                .align(rune::Align::Center)
                                .grow(1.),
                        )
                        .child(self.glyph(t::reading_bigger(), &ic::PLUS, |s| s.font_size = (s.font_size + 2.).min(39.))),
                );
                let auto = pick(t::mobile_theme_auto(), s.paper == 3, false, |s| s.paper = 3);
                let light = pick(t::mobile_appearance_light(), s.paper == 0, false, |s| s.paper = 0);
                let sepia = pick(t::mobile_sepia(), s.paper == 1, false, |s| s.paper = 1);
                let dark = pick(t::mobile_appearance_dark(), s.paper == 2, false, |s| s.paper = 2);
                if width - 32. < 420. {
                    items.push(row().w_full().gap(8.).child(auto).child(light));
                    items.push(row().w_full().gap(8.).child(sepia).child(dark));
                } else {
                    items.push(row().w_full().gap(8.).child(auto).child(light).child(sepia).child(dark));
                }
                items.push(self.item(t::web_return_to_pdf(), |s| {
                    s.show(None);
                    s.back();
                }));
            }
            Colour => {
                let names = [t::colour_yellow(), t::colour_green(), t::colour_blue(), t::colour_purple(), t::colour_red(), t::colour_black()];
                if let Some(tool) = s.tool.or_else(|| s.selection.map(|_| Tool::Highlight)) {
                    let mut palette = row().w_full().center();
                    for (name, swatch) in names.into_iter().zip(markup::SWATCHES) {
                        let ring = if s.swatch(tool) == swatch { k.c.border_focus } else { Color::TRANSPARENT };
                        palette = palette.child(
                            self.button(name, move |s| {
                                if s.tool.is_none() {
                                    for t in [Tool::Highlight, Tool::Underline, Tool::Strikeout, Tool::Note] {
                                        s.colours.insert(t, swatch);
                                    }
                                } else {
                                    s.colours.insert(tool, swatch);
                                }
                                s.show(None);
                            })
                            .grow(1.)
                            .child(el().size(36., 36.).radius(18.).border(2., ring).center().child(self.swatch(swatch.paint(), 26.))),
                        );
                    }
                    items.push(palette);
                }
            }
            Tools => {
                for (tool, glyph) in [
                    (Tool::Highlight, &icons::HIGHLIGHT),
                    (Tool::Underline, &icons::UNDERLINE),
                    (Tool::Strikeout, &icons::STRIKE),
                    (Tool::Ink, &icons::INK),
                    (Tool::Note, &ic::COMMENT),
                    (Tool::AddText, &ic::OUTLINE_TEXT),
                    (Tool::EditText, &ic::PENCIL_LINE),
                    (Tool::Stamp, &STAMP),
                ] {
                    items.push(self.menu_row(tool_name(tool), glyph, move |s| s.select_tool(tool)));
                }
                items.push(self.menu_row(t::mobile_sign(), &icons::SIGN, MobileView::sign));
                rule(&mut items);
                items.push(self.danger_row(t::markup_redact(), &icons::REDACT, |s| s.select_tool(Tool::Redact)));
            }
            More => {
                if s.edit.as_ref().is_some_and(EditDoc::can_redo) {
                    items.push(self.menu_row(t::redo(), &icons::REDO, |s| {
                        s.redo();
                        s.show(None);
                    }));
                }
                items.push(self.menu_row(t::save(), &ic::DOWNLOAD, |s| s.show(Some(Save))));
                items.push(self.menu_row(t::reading_mode(), &ic::OUTLINE_TEXT, |s| s.show(Some(Read))));
                if !s.reading {
                    let toggle = self.switch(t::use_dark_pages(), s.dark_pages(), |s, dark| {
                        s.set_dark_pages(dark);
                        s.show(None);
                    });
                    items.push(row().w_full().center_y().pl(8.).gap(4.)
                        .child(icon(&ic::APPEARANCE, 22.).color(k.c.icon_base))
                        .child(toggle.key("mobile-dark-pages").grow(1.).shrink().min_w(0.)));
                }
                rule(&mut items);
                items.push(self.menu_row(t::pages(), &bars::PAGES, |s| s.show(Some(Pages))));
                items.push(self.menu_row(t::mobile_contents(), &ic::BULLET_LIST, |s| s.show(Some(Outline))));
                items.push(self.menu_row(t::menu_bookmarks(), &BOOKMARK, |s| s.show(Some(Bookmarks))));
                items.push(self.menu_row(t::layers(), &ic::CUBE, |s| s.show(Some(Layers))));
                rule(&mut items);
                items.push(self.menu_row(t::scope_tool(), &ic::PENCIL_LINE, |s| s.show(Some(Tools))));
                items.push(self.menu_row(t::web_arrange_pages(), &ic::OUTLINE_SLIDERS, |s| s.show(Some(Arrange))));
                rule(&mut items);
                items.push(self.menu_row(t::web_export_reduce(), &ic::OUTLINE_SHARE, |s| s.show(Some(Export))));
                items.push(self.menu_row(t::ocr_web_find(), &ic::MAGNIFYING_GLASS, |s| s.show(Some(Ocr))));
                rule(&mut items);
                items.push(self.menu_row(t::settings(), &ic::SETTINGS_GEAR, |s| s.show(Some(Settings))));
            }
            Settings => {
                items.push(text(t::mobile_appearance()).font(k.ty.ui_medium).color(k.c.text_muted).w_full().px(8.).py(8.));
                let choice = |label: &str, selected: bool, pick: Appearance| {
                    let mut b = self.button(label, move |s| s.set_appearance(pick)).grow(1.).px(12.);
                    if selected {
                        b = b.radius(24.).fill(k.c.bg_icon_button_contrast);
                    }
                    b.child(text(label.to_owned()).font(k.ty.ui_medium).color(if selected { k.c.submit_fg } else { k.c.text_base }).truncate())
                };
                items.push(
                    row()
                        .w_full()
                        .gap(8.)
                        .child(choice(t::mobile_appearance_system(), s.appearance == Appearance::System, Appearance::System))
                        .child(choice(t::mobile_appearance_light(), s.appearance == Appearance::Light, Appearance::Light))
                        .child(choice(t::mobile_appearance_dark(), s.appearance == Appearance::Dark, Appearance::Dark)),
                );
                items.push(self.switch(t::dark_pages_default(), s.dark_pages_default(), MobileView::set_dark_pages_default).key("mobile-dark-pages-default"));
                items.push(text(t::mobile_dark_pages_about()).font(k.ty.small).color(k.c.text_muted).wrap().w_full().px(8.).pb(8.));
                items.push(self.switch(t::settings_recent_files(), s.keep_recents(), MobileView::set_keep_recents).key("mobile-recent-files"));
                items.push(link(t::web_privacy(), Privacy));
                items.push(
                    self.item(&t::whats_new_in(reader_view_core::releases::current().version), |s| {
                        s.show(None);
                        s.whats_new.show();
                    })
                    .key("whats-new"),
                );
                if !s.recent_files().is_empty() {
                    items.push(self.item(t::web_clear_recents(), MobileView::clear_recents));
                }
            }
            Privacy => items.push(info(t::web_privacy_about())),
            Arrange => {
                let run = |action: Action| {
                    move |s: &mut MobileView| match s.organize(action) {
                        Ok(()) => s.show(None),
                        Err(e) => s.report(e),
                    }
                };
                items.push(self.menu_row(t::rotate_right(), &ic::OUTLINE_ROTATE_CLOCKWISE, run(Action::Rotate)));
                rule(&mut items);
                if s.page() > 0 {
                    items.push(self.menu_row(t::web_move_earlier(), &ic::ARROW_LEFT, run(Action::Earlier)));
                }
                if s.page() + 1 < s.layout.len() {
                    items.push(self.menu_row(t::web_move_later(), &ic::ARROW_RIGHT, run(Action::Later)));
                }
                if s.layout.len() > 1 {
                    rule(&mut items);
                }
                items.push(self.menu_row(t::pages_duplicate(), &ic::COPY, run(Action::Duplicate)));
                items.push(self.menu_row(t::mobile_insert_blank_page(), &ic::PLUS, run(Action::Insert)));
                if s.layout.len() > 1 {
                    rule(&mut items);
                    items.push(self.danger_row(t::mobile_delete_page(), &ic::TRASH, run(Action::Delete)));
                }
            }
            Layers => {
                let layers = s.layer_rows();
                if layers.is_empty() {
                    items.push(info(t::layers_empty()));
                }
                for (i, (name, on, _)) in layers.into_iter().enumerate() {
                    let label = if on { t::layer_hide(&name) } else { t::layer_show(&name) };
                    items.push(self.item(&label, move |s| s.toggle_layer(i)));
                }
            }
            Export => {
                for (label, format) in [
                    (t::web_export_plain_text(), Format::Text),
                    (t::web_export_markdown(), Format::Markdown),
                    (t::mobile_export_word(), Format::Word),
                    (t::mobile_export_excel(), Format::Excel),
                    (t::reduce_title(), Format::Reduce),
                ] {
                    items.push(self.item(label, move |s| {
                        if s.export(format).is_ok() {
                            s.show(None);
                        }
                    }));
                }
            }
            Ocr => {
                items.push(info(t::web_ocr_about()));
                items.push(self.primary(t::ocr_web_find(), |s| {
                    if let Some(d) = s.doc.clone() {
                        s.request(Request::Ocr(d));
                    }
                    s.show(None);
                }));
            }
            Note => items.push(info(&s.input.text)),
            ConfirmRedaction => {
                items.push(info(t::redact_about()));
                items.push(info(t::web_redact_about_properties()));
                items.push(
                    self.button(t::redact_apply(), |s| match s.mark(Tool::Redact) {
                        Ok(()) => {
                            s.tool = None;
                            s.show(None);
                            s.error = None;
                        }
                        Err(e) => s.report(e),
                    })
                    .child(text(t::redact_apply()).font(k.ty.ui_medium).color(k.c.danger.fg)),
                );
            }
            Input => {
                items.push(row().w_full().child(self.field(title)));
                items.push(self.primary(t::done(), MobileView::finish_form_input));
            }
            Close => {
                items.push(info(t::save_changes_about()));
                items.push(self.menu_row(t::save(), &ic::DOWNLOAD, |s| s.show(Some(Save))));
                rule(&mut items);
                items.push(self.danger_row(t::dont_save(), &ic::CLOSE, MobileView::discard_and_close));
            }
            Save => {
                for (label, request) in [
                    (t::save_as(), Request::Save as fn(String, Vec<u8>) -> Request),
                    (t::ocr_models_download(), Request::Download),
                    (t::mobile_share(), Request::Share),
                    (t::web_save_to_drive(), Request::DriveSave),
                ] {
                    items.push(self.item(label, move |s| s.send_pdf(request)));
                }
            }
            TabMenu => {
                let id = s.menu_target;
                let grouped = id
                    .and_then(|id| s.pages.iter().find(|p| p.id == id))
                    .and_then(|p| p.group)
                    .is_some();
                if grouped {
                    items.push(self.menu_row(
                        t::remove_from_group(),
                        &ic::OUTLINE_XMARK,
                        move |s| {
                            if let Some(id) = id {
                                s.set_tab_group(id, None);
                            }
                            s.show(None);
                        },
                    ));
                }
                if !s.tab_groups.is_empty() {
                    items.push(
                        self.menu_row(t::add_to_group(), &ic::FOLDER, |s| s.show(Some(TabGroups))),
                    );
                }
                items.push(self.menu_row(t::add_new_tab_group(), &ic::PLUS, move |s| {
                    if let Some(id) = id {
                        s.new_tab_group(id);
                    }
                    s.show(None);
                }));
                rule(&mut items);
                items.push(self.danger_row(t::close_tab(), &ic::CLOSE, move |s| {
                    s.show(None);
                    if let Some(id) = id {
                        s.close_tab_id(id);
                    }
                }));
            }
            TabGroups => {
                let target = s.menu_target;
                for group in &s.tab_groups {
                    let gid = group.id;
                    let label = MobileView::group_label(group);
                    let ink = tabs::group_color(group.color, s.dark);
                    let row_button = self
                        .button(&label, move |s| {
                            if let Some(id) = target {
                                s.set_tab_group(id, Some(gid));
                            }
                            s.show(None);
                        })
                        .w_full()
                        .h(48.)
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .px(8.)
                                .gap(12.)
                                .child(self.swatch(ink, 16.))
                                .child(
                                    text(label.clone())
                                        .font(k.ty.ui)
                                        .color(k.c.text_base)
                                        .truncate()
                                        .min_w(0.)
                                        .grow(1.),
                                ),
                        );
                    items.push(row_button);
                }
                items.push(self.menu_row(t::new_tab_group(), &ic::PLUS, move |s| {
                    if let Some(id) = target {
                        s.new_tab_group(id);
                    }
                    s.show(None);
                }));
            }
            GroupMenu => {
                let group = s.menu_group;
                let collapsed = group
                    .and_then(|g| s.group_at(g))
                    .is_some_and(|g| g.collapsed);
                items.push(self.menu_row(t::open_in_group(), &ic::OPEN_FILE, move |s| {
                    if let Some(g) = group {
                        s.request_open_in_group(g);
                    } else {
                        s.show(None);
                    }
                }));
                items.push(
                    self.menu_row(t::rename_tab_group(), &ic::PENCIL_LINE, move |s| {
                        if let Some(g) = group {
                            s.start_group_rename(g);
                        } else {
                            s.show(None);
                        }
                    }),
                );
                items.push(
                    self.menu_row(t::change_group_color(), &ic::OUTLINE_DOTS, |s| {
                        s.show(Some(GroupColor))
                    }),
                );
                items.push(self.menu_row(
                    if collapsed {
                        t::expand_tab_group()
                    } else {
                        t::collapse_tab_group()
                    },
                    if collapsed {
                        &ic::CHEVRON_RIGHT
                    } else {
                        &ic::CHEVRON_DOWN
                    },
                    move |s| {
                        if let Some(g) = group {
                            s.toggle_tab_group(g);
                        }
                        s.show(None);
                    },
                ));
                rule(&mut items);
                items.push(
                    self.menu_row(t::ungroup_tabs(), &ic::OUTLINE_PAIR, move |s| {
                        if let Some(g) = group {
                            s.ungroup_tabs(g);
                        }
                        s.show(None);
                    }),
                );
                rule(&mut items);
                items.push(self.danger_row(t::close_tab_group(), &ic::CLOSE, move |s| {
                    if let Some(g) = group {
                        s.close_tab_group(g);
                    }
                    if s.sheet() == Some(GroupMenu) {
                        s.show(None);
                    }
                }));
            }
            GroupColor => {
                let group = s.menu_group;
                let current = group.and_then(|g| s.group_at(g)).map_or(0, |g| g.color % 8);
                for row_index in 0..2u8 {
                    let mut palette_row = row().w_full().gap(8.);
                    for col_index in 0..4u8 {
                        let i = row_index * 4 + col_index;
                        let name = tabs::group_color_name(i);
                        let ink = tabs::group_color(i, s.dark);
                        let mut swatch_button = self
                            .button(name, move |s| {
                                if let Some(g) = group {
                                    s.set_tab_group_color(g, i);
                                }
                                s.show(Some(GroupMenu));
                            })
                            .grow(1.)
                            .h(64.)
                            .child(col().center().gap(4.).child(self.swatch(ink, 24.)).child(
                                text(name.to_owned()).font(k.ty.small).color(k.c.text_base),
                            ));
                        if i == current {
                            swatch_button = swatch_button
                                .radius(16.)
                                .fill(k.c.bg_accent.alpha(0.14))
                                .border(1., k.c.bg_accent);
                        }
                        palette_row = palette_row.child(swatch_button);
                    }
                    items.push(palette_row);
                }
            }
            GroupName => {
                items.push(row().w_full().child(self.group_name_field()));
                items.push(self.primary(t::done(), MobileView::commit_group_rename));
            }
            Sign => {}
            Find => unreachable!(),
        }
        let read_narrow = width - 32. < 420.;
        let max_height = (h - top - bottom - if centered { 48. } else { 12. }).max(1.);
        let height = match sheet {
            _ if two_columns => {
                let rows = items.len().div_ceil(2) as f32;
                68. + rows.min(((max_height - 68.) / 48.).floor().max(1.)) * 48.
            }
            Pages => {
                let rows = s.layout.len().saturating_sub(s.grid).min(6).div_ceil(3);
                let cell = grid_thumb_h(grid_cell(width - 32.)) + 28.;
                84. + rows as f32 * (cell + 8.) + if s.layout.len() > 6 { 48. } else { 0. }
            }
            More => 84. + (items.len() - 4) as f32 * 52. + 4. * 21.,
            Arrange => {
                let rules = if s.layout.len() > 1 { 3 } else { 1 };
                84. + (items.len() - rules) as f32 * 52. + rules as f32 * 21.
            }
            Tools => 84. + 10. * 52. + 21.,
            Note | ConfirmRedaction => 370.,
            Read => {
                if read_narrow {
                    336.
                } else {
                    290.
                }
            }
            _ => 84. + items.len() as f32 * 52. + if matches!(sheet, Privacy | Ocr) { 90. } else { 0. },
        };
        let height = height.min(max_height);
        let y = (if centered { top + (h - top - bottom - height) / 2. } else { h - bottom - height }) + s.sheet_offset;
        let head = row()
            .w_full()
            .h(56.)
            .center_y()
            .child(text(title.to_owned()).font(TextStyle::new(18., 600.)).color(k.c.text_base).grow(1.).min_w(0.).truncate_middle())
            .child(self.glyph(t::close(), &ic::CLOSE, MobileView::back).key("close-sheet"));
        let mut body = col().key(format!("sheet-{sheet:?}")).w_full().grow(1.).min_h(0.).scroll(ScrollSpec::default()).gap(4.);
        if two_columns {
            body = body.gap(0.);
            let cell = (width - 40.) * 0.5;
            let mut actions = items.into_iter();
            while let Some(first) = actions.next() {
                let mut pair = row().w_full().h(48.).gap(8.).child(first.w(cell));
                if let Some(second) = actions.next() {
                    pair = pair.child(second.w(cell));
                }
                body = body.child(pair);
            }
        } else {
            for item in items {
                body = body.child(item);
            }
        }
        let mut panel = col()
            .key("mobile-sheet")
            .absolute(x, y)
            .size(width, if centered { height } else { height + bottom + 16. })
            .radius(16.)
            .fill(k.c.bg_base)
            .px(16.);
        if centered {
            panel = panel.pb(12.);
        }
        if sheet == Read || s.dark {
            panel = panel.border(1., k.c.border_base);
        }
        panel = panel
            .role("dialog")
            .label(title.to_string())
            .child(head)
            .child(body)
            .on_background_press(|_: &mut H| {})
            .drag_threshold(8.)
            .claims_drag_axis(false)
            .on_drag(move |h: &mut H, d: &mut rune::Drag, _: &mut Tx| {
                let s = h.mobile();
                if d.phase == rune::Phase::Up {
                    if !d.cancelled && (d.dy > height * 0.3 || d.velocity[1] > 700.) {
                        s.back();
                    }
                    s.sheet_offset = 0.;
                } else {
                    s.sheet_offset = d.dy.max(0.);
                }
            });
        if !centered {
            panel = panel.child(el().h(bottom + 28.));
        }
        let scrim = el()
            .absolute(0., 0.)
            .size(w, h)
            .fill(Color::BLACK.alpha(if sheet == Read { 0.12 } else { 0.35 }))
            .on_background_press(|h: &mut H| h.mobile().back());
        root.child(scrim).child(panel)
    }

    fn grid(&self, width: f32) -> El {
        let s = self.s;
        let k = self.k;
        let mut grid = col().w_full().gap(8.);
        let n = s.layout.len();
        let cell = grid_cell(width);
        let paper_color = reader_view_core::tiles::solid_color(Some(s.page_theme().paper()));
        let rows = n.saturating_sub(s.grid).min(6).div_ceil(3).max(1) as f32;
        let available = s.viewport[1] - s.insets[0] - s.insets[2] - 96. - if n > 6 { 48. } else { 0. };
        let thumb = grid_thumb_h(cell).min((available / rows - 36.).floor().max(48.));
        let cell_h = (thumb + 28.).ceil();
        for start in (s.grid..(s.grid + 6).min(n)).step_by(3) {
            let mut line = row().w_full().gap(8.).justify_center();
            for i in start..(start + 3).min(n) {
                let size = s.layout.sizes[i];
                let scale = ((cell - 8.) / size.w.max(1.)).min(thumb / size.h.max(1.)).max(0.001);
                let mut paper = el().size(size.w * scale, size.h * scale).fill(paper_color);
                if let Some((_, px)) = s.thumbs.iter().find(|(p, _)| *p == i) {
                    paper = paper.pixels(px);
                }
                let page = self
                    .button(&t::mobile_page(i + 1), move |s| {
                        s.goto(i);
                        s.show(None);
                    })
                    .size(cell, cell_h)
                    .fill(k.c.layer_02)
                    .radius(8.)
                    .border(1., if i == s.page() { k.c.border_focus } else { k.c.border_base })
                    .child(col().center().gap(4.).child(paper).child(text((i + 1).to_string()).font(k.ty.small).color(k.c.text_base)));
                line = line.child(page);
            }
            grid = grid.child(line);
        }
        let mut steps = row().w_full();
        if s.grid > 0 {
            steps = steps.child(self.word(t::web_previous(), |s| {
                s.grid = s.grid.saturating_sub(6);
                s.thumbs.clear();
            }));
        }
        if s.grid + 6 < n {
            steps = steps.child(el().grow(1.)).child(self.word(t::web_next(), |s| {
                s.grid += 6;
                s.thumbs.clear();
            }));
        }
        grid.child(steps)
    }
}

impl MobileView {
    pub(crate) fn thumbnail_tick(&mut self) -> bool {
        if self.sheet != Some(Pages) {
            return false;
        }
        let Some(doc) = &self.doc else {
            return false;
        };
        let Some(i) = (self.grid..(self.grid + 6).min(doc.page_count())).find(|i| !self.thumbs.iter().any(|(page, _)| page == i)) else {
            return false;
        };
        let size = self.layout.sizes[i];
        let [w, h] = self.viewport;
        let cell = grid_cell((sheet_width(w, h, self.insets) - 32.).max(1.));
        let target = (cell - 8.).max(grid_thumb_h(cell)).max(1.);
        let dpi = if self.scale.is_finite() { self.scale.max(1.) } else { 1. };
        let pixels = (target * dpi).max(256.);
        let mut req = reader_core::RenderRequest::page(i, pixels / size.w.max(size.h).max(1.));
        req.theme = self.page_theme();
        let px = rune::Pixels::new();
        if let Ok(b) = doc.render(&req, &reader_core::CancelToken::new()) {
            px.set(b.width, b.height, b.data);
        }
        self.thumbs.push((i, px));
        true
    }
}

/// Tablets show sheets as centred cards; phones keep them as full-width bottom sheets.
pub(super) fn sheet_centered(w: f32, h: f32) -> bool {
    w >= 600. && h >= 600.
}

pub(super) fn sheet_width(w: f32, h: f32, insets: [f32; 4]) -> f32 {
    let [_, right, _, left] = insets;
    let available = (w - left - right).max(1.);
    if sheet_centered(w, h) { (available - 48.).clamp(1., 560.) } else { available.clamp(1., 640.) }
}

/// Three columns, capped so tablets do not stretch thumbnails across the card.
fn grid_cell(width: f32) -> f32 {
    ((width - 16.) / 3.).clamp(1., 140.)
}

fn grid_thumb_h(cell: f32) -> f32 {
    ((cell - 8.) * 1.1).clamp(1., 120.)
}
