use super::*;
use reader_view_core::releases;
use rune::ScrollSpec;

impl MobileView {
    pub(crate) fn dismiss_whats_new(&mut self) {
        self.whats_new.open = false;
        self.sheet_offset = 0.;
    }
}

impl<H: Host> Ui<'_, H> {
    pub(super) fn whats_new_dialog(&self, root: El) -> El {
        let s = self.s;
        let k = self.k;
        let [w, h] = s.viewport;
        let [top, right, bottom, left] = s.view_insets();
        let centered = sheets::sheet_centered(w,h);
        let width = sheets::sheet_width(w,h,s.view_insets());
        let x = left + (w - left - right - width) / 2.;
        let height = (h - top - bottom - 12.).clamp(1., 610.);
        let release = releases::current();
        let version = release.version;
        let pill = format!("v{version}");
        let head = row()
            .w_full()
            .h(56.)
            .center_y()
            .gap(8.)
            .child(
                row()
                    .grow(1.)
                    .min_w(0.)
                    .center_y()
                    .gap(8.)
                    .child(text(t::whats_new().to_owned()).font(TextStyle::new(18., 600.)).color(k.c.text_base).truncate())
                    .child(
                        el()
                            .shrink()
                            .h(22.)
                            .px(8.)
                            .radius(11.)
                            .center()
                            .fill(k.c.bg_accent.alpha(0.14))
                            .child(text(pill).font(TextStyle::new(12., 600.)).color(k.c.text_accent)),
                    ),
            )
            .child(self.glyph(t::close(), &ic::CLOSE, MobileView::dismiss_whats_new).key("close-whats-new"))
            .touch_drags_at_once()
            .on_drag(move |h: &mut H, d: &mut rune::Drag, _: &mut Tx| {
                let s = h.mobile();
                s.sheet_offset = d.dy.max(0.);
                if d.phase == rune::Phase::Up {
                    if !d.cancelled && (d.dy > height * 0.3 || d.velocity[1] > 700.) {
                        s.dismiss_whats_new();
                    } else {
                        s.sheet_offset = 0.;
                    }
                }
            });
        let mut body = col()
            .key("whats-new-body")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .scroll(ScrollSpec::default())
            .gap(22.)
            .pt(8.)
            .pb(12.)
            .child(text(t::web_release_scope()).font(k.ty.ui).color(k.c.text_muted).wrap().w_full());
        for section in &release.sections {
            let mut group = col()
                .w_full()
                .gap(10.)
                .child(text(section.title.to_owned()).font(TextStyle::new(15., 600.)).color(k.c.text_base).wrap().w_full());
            for bullet in &section.bullets {
                group = group.child(
                    row()
                        .w_full()
                        .items_start()
                        .gap(10.)
                        .child(el().size(6., 6.).radius(3.).fill(k.c.bg_accent).mt(8.))
                        .child(
                            text((*bullet).to_owned())
                                .font(TextStyle::new(15., 440.).lh(22.))
                                .color(k.c.text_muted)
                                .wrap()
                                .grow(1.)
                                .min_w(0.),
                        ),
                );
            }
            body = body.child(group);
        }
        let y = if centered { top + (h-top-bottom-height) / 2. } else { h - bottom - height };
        let panel = col()
            .key("whats-new-dialog")
            .absolute(x, y + s.sheet_offset)
            .size(width, if centered { height } else { height + bottom + 16. })
            .radius(16.)
            .border(1., k.c.border_base)
            .fill(k.c.bg_base)
            .px(16.)
            .role("dialog")
            .label(t::whats_new_in(version))
            .child(head)
            .child(body)
            .child(el().h(if centered { 12. } else { bottom + 28. }))
            .modal(true, |h: &mut H| h.mobile().dismiss_whats_new());
        root.child(el().absolute(0., 0.).size(w, h).fill(Color::BLACK.alpha(0.35)).a11y_hidden()).child(panel)
    }

    /// On its own above the dock; over the status pills, it tops their stack (`ui.rs`).
    pub(super) fn whats_new_toast(&self, root: El) -> El {
        let s = self.s;
        let w = s.viewport[0];
        let width = (w - 32.).clamp(1., 560.);
        let bottom = if s.doc.is_some() { 102. } else { 24. };
        root.child(self.whats_new_card(width).pin(Some((w - width) / 2.), None, None, Some(s.view_insets()[2] + bottom)))
    }

    pub(super) fn whats_new_card(&self, width: f32) -> El {
        let k = self.k;
        let version = releases::current().version;
        row()
            .key("whats-new-toast")
            .w(width)
            .min_h(56.)
            .center_y()
            .padding(4.)
            .radius(28.)
            .fill(k.c.bg_base)
            .border(1., k.c.border_base)
            .role("status")
            .on_escape(|h: &mut H, _: &mut Tx| h.mobile().whats_new.notice = false)
            .child(
                text(t::now_using(version))
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .wrap()
                    .grow(1.)
                    .min_w(0.)
                    .px(8.),
            )
            .child(self.glyph(t::close(), &ic::CLOSE, |s| s.whats_new.notice = false).key("dismiss-whats-new"))
            .child(
                self.primary(t::see_whats_new(), |s| {
                    s.show(None);
                    s.whats_new.show();
                })
                .key("see-whats-new")
                .shrink(),
            )
    }
}
