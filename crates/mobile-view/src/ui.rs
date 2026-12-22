use super::*;
use reader_i18n::t;
use reader_view_core::icons;
use rune::{Icon, ScrollSpec, TextStyle, TouchPhase};
use std::marker::PhantomData;

mod bars;
mod forms;
mod loupe;
mod ocr;
mod reading;
pub(super) use reading::ReadingPage;
mod sheets;
mod signature;
mod tabs;
mod whats_new;

struct Ui<'a, H> {
    s: &'a MobileView,
    k: &'a Kit,
    host: PhantomData<H>,
}
impl MobileView {
    pub fn view(&self, k: &Kit) -> El {
        self.embedded::<Self>(k)
    }
    pub fn embedded<H: Host>(&self, k: &Kit) -> El {
        Ui::<H> { s: self, k, host: PhantomData }.root()
    }
}

impl<H: Host> Ui<'_, H> {
    fn paper(&self) -> Color {
        reader_view_core::tiles::solid_color(Some(self.s.page_theme().paper()))
    }

    fn button(&self, label: &str, action: impl Fn(&mut MobileView) + 'static) -> El {
        el().h(48.).min_w(48.).center().role("button").label(label.to_owned()).on_press(move |host: &mut H| action(host.mobile()))
    }
    fn glyph(&self, label: &str, glyph: &'static Icon, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.button(label, action).w(48.).child(icon(glyph, 22.).color(self.k.c.icon_base))
    }
    fn word(&self, label: &str, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.button(label, action).px(12.).child(text(label.to_owned()).font(self.k.ty.ui_medium).color(self.k.c.text_base).truncate())
    }
    fn primary(&self, label: &str, action: impl Fn(&mut MobileView) + 'static) -> El {
        self.button(label, action)
            .px(16.)
            .radius(24.)
            .fill(self.k.c.bg_icon_button_contrast)
            .child(text(label.to_owned()).font(self.k.ty.ui_medium).color(self.k.c.submit_fg))
    }
    fn root(&self) -> El {
        let s = self.s;
        let [w, h] = s.viewport;
        let mut root = el().key("mobile-board").w_full().h_full().clip_soft(0.);
        let opening = s.opening.is_some() && s.doc.is_some();
        if opening {
            // The normal renderer is already feeding the final layout, including a recent
            // document's restored scroll. Don't expose bare sheets between those jobs.
            root = root.child(self.home().inert());
        } else if let Some(doc) = &s.doc {
            root = root.child(if s.reading {
                self.read(doc)
            } else {
                self.canvas(doc)
            });
            if s.chrome {
                // Find and compact editors take the row beneath the main toolbar.
                if s.horizontal_tabs() && !matches!(s.sheet, Some(Sheet::Find | Sheet::Input | Sheet::Sign)) {
                    root = root.child(self.horizontal_tabs_bar());
                }
                root = match s.sheet {
                    // A compact IME editor owns the top row, including its own Close action.
                    Some(Sheet::Find | Sheet::Input | Sheet::Sign)
                        if h - s.view_insets()[0] - s.view_insets()[2] < 240. =>
                    {
                        root
                    }
                    Some(Sheet::Find | Sheet::Input) => root.child(self.top_bar(false, false)),
                    _ => self.bars(root, doc.page_count()),
                };
            }
        } else {
            root = root.child(self.home());
        }
        if let Some(sheet) = s.sheet {
            root = self.sheet(root, sheet);
        }
        let message = s.error.as_ref().or(s.progress.as_ref());
        let recognition = s.ocr_prompt().filter(|_| !opening);
        let toast = s.whats_new.notice && s.sheet.is_none();
        if message.is_some() || recognition.is_some() {
            let [_, right, bottom, left] = s.view_insets();
            let width = (w - left - right - 32.).clamp(1., 560.);
            let above_dock = if s.doc.is_some() && !opening && s.chrome && s.tool.is_none() && !s.reading {
                136.
            } else {
                84.
            };
            // One stack, whatever their heights: What's new, then recognition, then an error.
            let mut pills = col()
                .key("mobile-pills")
                .pin(Some(left + (w - left - right - width) / 2.), None, None, Some(bottom + above_dock))
                .w(width)
                .gap(8.)
                .children(toast.then(|| self.whats_new_card(width)))
                .children(recognition.map(|prompt| self.ocr_pill(prompt, width)));
            if let Some(msg) = message {
                let mut pill = row()
                    .key("mobile-message")
                    .w(width)
                    .min_h(56.)
                    .center_y()
                    .px(8.)
                    .radius(28.)
                    .fill(self.k.c.bg_base)
                    .border(1., self.k.c.border_base)
                    .role("alert");
                if s.error.is_some() {
                    pill = pill.child(icon(&ic::CIRCLE_EXCLAMATION, 20.).color(self.k.c.danger.fg));
                }
                pill = pill.child(
                    text(msg.clone())
                        .font(self.k.ty.ui)
                        .color(self.k.c.text_base)
                        .wrap()
                        .grow(1.)
                        .min_w(0.)
                        .px(8.),
                );
                if s.error.is_some() {
                    if let Some(retry) = s.retry {
                        pill = pill.child(self.word(t::drive_try_again(), move |s| {
                            s.error = None;
                            s.retry = None;
                            retry(s);
                        }));
                    }
                    pill = pill.child(self.glyph(t::close(), &ic::CLOSE, |s| {
                        s.error = None;
                        s.retry = None;
                    }));
                }
                pills = pills.child(pill);
            }
            root = root.child(pills);
        } else if toast {
            root = self.whats_new_toast(root);
        }
        if s.whats_new.open {
            root = self.whats_new_dialog(root);
        }
        if let Some(loupe) = self.loupe() {
            root = root.child(loupe);
        }
        let window = s.window;
        let total = if s.rail_active() { s.rail_total() } else { 0. };
        let content = el()
            .key("mobile-content")
            .absolute(s.content_x(), 0.)
            .size((window[0] - total).max(1.), window[1])
            .child(root);
        let mut outer = el()
            .key("mobile-view")
            .w_full()
            .h_full()
            .fill(self.k.c.bg_base)
            .instant_entrances()
            .instant_changes()
            .child_exit_motion(rune::Anim::INSTANT)
            .on_layout_tx(|host: &mut H, r: [f32; 4], tx: &mut Tx| {
                let s = host.mobile();
                s.set_window([r[2], r[3]]);
                let size = s.content_size();
                if size != s.viewport || s.scale != tx.scale() {
                    s.resize(size, tx.scale());
                } else {
                    tx.live_only();
                }
            })
            .child(content);
        if s.rail_active() {
            outer = outer.child(self.tab_rail());
        }
        outer
    }
    fn swatch(&self, ink: Color, size: f32) -> El {
        let outline = if self.s.dark { Color::WHITE.alpha(0.55) } else { Color::BLACK.alpha(0.25) };
        el().size(size, size).radius(size * 0.5).fill(ink).border(1.5, outline)
    }
    fn home(&self) -> El {
        let s = self.s;
        let k = self.k;
        // The shared sample the desktop and phones open from their empty Home.
        const SAMPLE: &[u8] = include_bytes!("../../../apps/sample/Sample.pdf");
        let [w, h] = s.viewport;
        let [top, right, bottom, left] = s.view_insets();
        let height = (h - top - bottom - 64.).max(1.);
        let split = height < 370. && w - left - right >= 600.;
        let width = (w - left - right - 32.).clamp(1., if split { 680. } else { 560. });
        let column = if split { (width - 24.) * 0.5 } else { width };
        let x = left + (w - left - right - width) / 2.;
        let header = row()
            .absolute(x, top + 4.)
            .size(width, 56.)
            .center_y()
            .child(text(s.brand.clone()).font(TextStyle::new(22., 600.)).color(k.c.text_base).grow(1.).truncate())
            .child(self.glyph(t::settings(), &ic::SETTINGS_GEAR, |s| s.show(Some(Sheet::Settings))).key("mobile-settings"));
        let mut body = col().key("mobile-home").absolute(x, top + 64.).size(column, height).scroll(ScrollSpec::default()).center_y().gap(8.);
        if s.home_recents().is_empty() {
            body = body
                .child(el().h(if split { ((height - 160.) * 0.5).max(0.) } else { ((h - top - bottom - 360.) * 0.41).max(0.) }))
                .child(
                    el().size(64., 64.)
                        .center()
                        .radius(20.)
                        .fill(k.c.bg_accent.alpha(0.1))
                        .child(icon(&ic::FILE_DOCUMENT, 32.).color(k.c.icon_accent)),
                )
                .child(text(t::mobile_nothing_to_read()).font(TextStyle::new(24., 600.)).color(k.c.text_base))
                .child(text(t::web_files_stay_local()).font(k.ty.ui).color(k.c.text_muted))
                .child(el().h(12.));
        } else {
            body = body.child(text(t::web_recent_files()).font(k.ty.ui_medium).color(k.c.text_muted).w_full().pt(8.));
            for file in s.home_recents() {
                let open = file.id.clone();
                let remove = open.clone();
                let title = col()
                    .min_w(0.)
                    .grow(1.)
                    .gap(3.)
                    .child(text(file.name.clone()).font(k.ty.ui_medium).color(k.c.text_base).truncate_middle())
                    .child(text(t::mobile_page(file.page + 1)).font(k.ty.small.features("'tnum' 1")).color(k.c.text_muted));
                let row_button = self
                    .button(&file.name, move |s| s.choose_recent(&open))
                    .grow(1.)
                    .min_w(0.)
                    .h(56.)
                    .child(row().w_full().center_y().gap(12.).px(8.).child(icon(&ic::FILE_DOCUMENT, 22.).color(k.c.icon_muted)).child(title));
                body = body.child(row().w_full().center_y().child(row_button).child(self.glyph(
                    &t::web_remove_recent(&file.name),
                    &ic::CLOSE,
                    move |s| s.remove_recent(&remove),
                )));
            }
            body = body.child(el().h(8.));
        }
        let action = column.min(320.);
        let actions = col()
            .w(action)
            .gap(8.)
            .child(self.primary(t::mobile_open_a_pdf(), |s| s.request(Request::Open)).key("mobile-open").w(action).radius(12.))
            .child(
                self.word(t::web_open_from_drive(), |s| s.request(Request::DriveOpen))
                    .w(action)
                    .radius(12.)
                    .fill(k.c.layer_01)
                    .border(1., k.c.border_base),
            )
            .child(
                self.word(t::mobile_try_sample(), |s| {
                    if let Err(e) = s.open_bytes("Sample.pdf", SAMPLE.to_vec()) {
                        s.report(e);
                    }
                })
                .w(action)
                .radius(12.)
                .fill(k.c.layer_01)
                .border(1., k.c.border_base),
            );
        let home = el().size(w, h).child(header);
        if split {
            let y = top + 64. + ((height - 160.) * 0.5).max(0.);
            home.child(body).child(actions.absolute(x + width - action, y).h(height.min(160.)).scroll(ScrollSpec::default()))
        } else {
            home.child(body.child(actions))
        }
    }
    fn canvas(&self, doc: &Document) -> El {
        let s = self.s;
        let [w, h] = s.viewport;
        let mut canvas = el()
            .key("mobile-canvas")
            .size(w, h)
            .fill(self.k.c.layer_02)
            .clip_soft(0.)
            .on_wheel(|host: &mut H, event: rune::WheelEvent, _: &mut Tx| {
                host.mobile().pan(-event.dx, -event.dy);
                true
            })
            .on_magnify(|host: &mut H, event: rune::MagnifyEvent, _: &mut Tx| {
                host.mobile().zoom_at(1. + event.delta, Point::new(event.x, event.y));
                true
            })
            .on_touch(|host: &mut H, e: rune::TouchEvent, tx: &mut Tx| {
                let phase = match e.phase {
                    TouchPhase::Started => Phase::Start,
                    TouchPhase::Moved => Phase::Move,
                    TouchPhase::Ended => Phase::End,
                    TouchPhase::Cancelled => Phase::Cancel,
                };
                let s = host.mobile();
                let before = (s.visible(), s.page());
                s.touch(phase, e.id, Point::new(e.x, e.y), e.time);
                if phase == Phase::Move && s.gesture.panning() && s.live_pan(before.0, before.1) {
                    tx.live_only();
                }
                tx.wake_after(std::time::Duration::ZERO);
                true
            })
            .on_drag(|host: &mut H, d: &mut rune::Drag, tx: &mut Tx| {
                if d.touch {
                    return;
                }
                let phase = match d.phase {
                    rune::Phase::Down => Phase::Start,
                    rune::Phase::Move => Phase::Move,
                    rune::Phase::Up if d.cancelled => Phase::Cancel,
                    rune::Phase::Up => Phase::End,
                };
                host.mobile().touch(phase, 0, Point::new(d.x, d.y), d.time);
                tx.wake_after(std::time::Duration::ZERO);
            });
        let selected = s.selected_rects();
        let z = s.zoom();
        let theme = s.page_theme();
        let night = theme == PageTheme::Night;
        // The UI may still be light. Lift dark inks only for live overlays; translucent
        // fills need less opacity to leave the page's light text readable.
        let on_paper = |c: Color| if night && c.luminance() < 0.2 { c.mix(Color::WHITE, 0.35) } else { c };
        let wash = |c: Color, opacity: f32| on_paper(c).alpha(if night { 0.18 } else { opacity });
        let selection = on_paper(self.k.c.bg_accent);
        let highlight = |r: Rect, color: Color| el().absolute(r.x0 * z, r.y0 * z).size(r.width() * z, r.height() * z).fill(color);
        let origin = s.origin();
        for i in s.visible() {
            let r = s.layout.page_rect(i);
            let mut page = s.paint.page(&s.layout, i, z, theme).absolute(r.x0, r.y0 - origin).live_offset(&s.offset);
            for (r, current) in s.hit_rects(i) {
                let hit = if current {
                    let accent = if night { selection } else { kit(false).c.bg_accent };
                    highlight(r, wash(accent, 0.28)).border(1., accent)
                } else {
                    highlight(r, wash(rune_theme_opencode::scale("amber", night, 8), 0.4))
                };
                page = page.child(hit);
            }
            let stroke = |points: &[Point], ink| {
                let points = points.iter().map(|p| [p.x * z, p.y * z]).collect::<Vec<_>>();
                let stroke = rune::shape::Shape::new().stroke(points, 2. * z, on_paper(ink));
                rune::canvas(stroke).absolute(0., 0.).size(r.width(), r.height())
            };
            let mark = |t: Tool, r: Rect, ink: Color| match t {
                Tool::Underline | Tool::Strikeout => {
                    let y = if t == Tool::Underline { r.y1 } else { (r.y0 + r.y1) * 0.5 };
                    el().absolute(r.x0 * z, y * z - 1.).size(r.width() * z, (z * 1.5).max(1.)).fill(on_paper(ink))
                }
                Tool::Highlight => highlight(r, wash(ink, 0.35)),
                Tool::Redact => highlight(r, reader_view_core::tiles::solid_color(Some(theme.ink([0, 0, 0, 255], false)))),
                _ => highlight(r, ink),
            };
            for (_, feedback) in s.feedback.iter().filter(|(p, _)| *p == i) {
                match feedback {
                    markup::Feedback::Mark(tool, ink, rects) => {
                        for r in rects {
                            page = page.child(mark(*tool, *r, *ink));
                        }
                    }
                    markup::Feedback::Stroke(ink, points) => page = page.child(stroke(points, *ink)),
                }
            }
            for (_, r) in selected.iter().filter(|(p, _)| *p == i) {
                let preview = match s.tool.filter(|_| s.marking()) {
                    Some(t @ (Tool::Underline | Tool::Strikeout | Tool::Highlight)) => mark(t, *r, s.swatch(t).paint()),
                    Some(Tool::Redact) => highlight(*r, (if night { Color::WHITE } else { Color::BLACK }).alpha(0.75)),
                    _ => highlight(*r, wash(selection, 0.3)),
                };
                page = page.child(preview);
            }
            // The shared tiles omit /NoZoom annotations. Keep their markers readable at fit width.
            for note in doc.annots(i).iter().filter(|a| a.note() && a.reply_to.is_none()) {
                let [r, g, b] = note.color.unwrap_or([1., 0.83, 0.23]).map(rune::color::srgb_decode);
                let marker = on_paper(Color { r, g, b, a: 1. });
                let fg = if marker.luminance() < 0.35 { Color::WHITE } else { Color::BLACK };
                page = page.child(
                    el().absolute(note.rect[0] * z, note.rect[1] * z)
                        .size(20., 20.)
                        .radius(4.)
                        .center()
                        .fill(marker)
                        .child(icon(&ic::COMMENT, 16.).color(fg)),
                );
            }
            if i == s.target.0 && s.stroke.len() > 1 {
                let ink = if s.tool == Some(Tool::Signature) { rune_theme_opencode::scale("blue", night, 11) } else { s.swatch(Tool::Ink).paint() };
                page = page.child(stroke(&s.stroke, ink));
            }
            canvas = canvas.child(self.committed(page, i, z));
        }
        if !s.marking()
            && let (Some((p, first)), Some((q, last))) = (selected.first(), selected.last())
        {
            // Keep the knobs outside the glyphs. The stems show the actual text boundaries.
            for (page, rect, start) in [(*p, first, true), (*q, last, false)] {
                let edge = if start { rect.x0 } else { rect.x1 };
                let pt = s.layout.to_view(page, Point::new(edge, rect.y0));
                let x = pt.x - s.scroll[0];
                let y = pt.y - s.scroll[1];
                let height = rect.height() * z;
                canvas = canvas
                    .child(el().absolute(x - 1., y).size(2., height).fill(selection))
                    .child(el().absolute(x - 5., if start { y - 10. } else { y + height }).size(10., 10.).radius(5.).fill(selection));
            }
        }
        canvas
    }
}

fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Highlight => t::mobile_highlight(),
        Tool::Underline => t::mobile_underline(),
        Tool::Strikeout => t::mobile_strike_through(),
        Tool::Ink => t::draw(),
        Tool::Note => t::mobile_add_note(),
        Tool::AddText => t::text_box(),
        Tool::EditText => t::mobile_edit_text(),
        Tool::Signature => t::mobile_sign(),
        Tool::Stamp => t::mobile_add_stamp(),
        Tool::Redact => t::markup_redact(),
    }
}
