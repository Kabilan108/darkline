//! One open document (its search, outline and edits) and its views: a camera each (zoom,
//! scroll, pinch, selection), dogfooded directly from `reader-rune-view`.

use crate::layout::Arrange;
use reader_core::{Document, LinkTarget, PageTheme};
pub use reader_rune_view::view::{
    BAR_REVEAL, BAR_STRIP, BAR_W, BAR_W_HOT, BarTrack, EXIT, Fit, Flip, Gesture, MOVE, Place, RETURN, Restore, Search, SearchMsg, View, VisKey, fit_zoom_of, initial_view,
};
use rune::time::Instant;
use std::collections::HashSet;
use std::path::PathBuf;

pub struct OutlineRow {
    pub depth: usize,
    pub title: String,
    pub page: Option<usize>,
    pub top: Option<f32>,
    /// Open in the file (`/Count` positive).
    pub open: bool,
    /// The entry's own action (a `SetOCGState`), run as well as its destination.
    pub action: Option<LinkTarget>,
}

pub fn default_page_theme() -> PageTheme {
    PageTheme::from_dark(crate::config::switch("dark-pages").unwrap_or(false))
}

pub fn new_view(theme: PageTheme) -> View {
    let mut view = View::new();
    view.page_theme = theme;
    view
}

pub struct Tab {
    pub id: u64,
    pub path: PathBuf,
    /// A Start tab (`+`, ⌘T): no file yet, the start screen in its place (start.rs). A file
    /// opened from it takes the tab (`App::open_path`); it's never kept with the session.
    pub start: bool,
    /// The tab group it belongs to (`App::tab_groups`), if any.
    pub group: Option<u64>,
    pub title: String,
    pub doc: Option<Document>,
    #[cfg(feature = "fs")]
    pub(crate) inbox: Option<std::sync::Arc<crate::files::watch::Inbox>>,
    pub error: Option<String>,
    /// `error` in words (`chrome::Failure`), and whether its Details are open.
    pub failure: Option<crate::chrome::Failure>,
    pub details: bool,
    /// The file's own `/PageLayout` and `/Direction` (cover page alone, right to left), read the
    /// first time a layout needs them.
    pub hints: Option<(bool, bool)>,
    pub search: Search,
    pub outline: Vec<OutlineRow>,
    /// Whether the document's outline has been read (empty before this means still loading, not
    /// confirmed absent).
    pub outline_loaded: bool,
    /// The sidebar's folding and filter of `outline`.
    pub ov: crate::outline::View,
    /// The sidebar's Layers panel: the document's layers as rows, and their folding.
    pub layers_ui: crate::layers::State,
    pub opened_at: Instant,
    pub first_paint: Option<f32>,
    pub edit: crate::edit::TabEdit,
    /// The camera, and a second one while the document is split against itself (the focused
    /// pane's is always `view`).
    pub view: View,
    pub second: Option<View>,
    /// View ▸ Dark pages applies to both panes until the tab closes.
    pub page_theme_override: Option<PageTheme>,
    /// The file needed repairing to be read (repair.rs).
    pub damaged: Option<crate::repair::Damaged>,
    /// The document's scripts: whether it has any, their session, what they ask (src/js.rs).
    pub js: crate::js::Scripts,
    /// Reading mode: the document as a column of text (reading/).
    pub reading: crate::reading::Reading,
    /// The page's 3D viewport, its model cache and the decode behind it (scene3d). Allocations
    /// wait until a page has a 3D annotation.
    pub scene3d: crate::scene3d::TabScene3D,
    /// A remote link's destination for the document opening in this tab, applied once it has
    /// (App::on_opened): the page the other file's link names.
    pub pending_remote_dest: Option<reader_core::gotor::RemoteDest>,
    /// Files outside this document's folder that the reader let a /GoToR link open: this tab's
    /// session only, never kept.
    pub approved_gotor: HashSet<std::path::PathBuf>,
    /// SyncTeX per-tab index presence, disk stamp, and forward-search highlight overlay.
    pub synctex: crate::synctex::TabState,
}

impl Tab {
    pub fn new(id: u64, path: PathBuf) -> Self {
        let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        Self {
            id,
            path,
            start: false,
            group: None,
            title,
            doc: None,
            #[cfg(feature = "fs")]
            inbox: None,
            error: None,
            failure: None,
            details: false,
            hints: None,
            search: Search::default(),
            outline: Vec::new(),
            outline_loaded: false,
            ov: Default::default(),
            layers_ui: Default::default(),
            opened_at: Instant::now(),
            first_paint: None,
            edit: Default::default(),
            view: new_view(default_page_theme()),
            second: None,
            page_theme_override: None,
            damaged: None,
            js: Default::default(),
            reading: Default::default(),
            scene3d: Default::default(),
            pending_remote_dest: None,
            approved_gotor: HashSet::new(),
            synctex: Default::default(),
        }
    }

    /// A Start tab: no file, the start screen, called New tab.
    pub fn start(id: u64) -> Self {
        Self { start: true, title: reader_i18n::t::mobile_new_tab().into(), ..Self::new(id, PathBuf::new()) }
    }

    /// Keep both cameras in step, including the one behind an inactive split.
    pub fn apply_page_theme(&mut self, default: PageTheme) -> bool {
        if self.page_theme_override == Some(default) {
            self.page_theme_override = None;
        }
        let theme = self.page_theme_override.unwrap_or(default);
        let changed = self.view.page_theme != theme;
        self.view.page_theme = theme;
        if let Some(v) = &mut self.second {
            v.page_theme = theme;
        }
        changed
    }

    /// The arrangement `per_row` gives this document: the spread options the reader chose, or
    /// as the file asks (read here the first time, so a document shown one page per row never
    /// reads them).
    pub fn arrangement(&mut self, per_row: u8) -> Arrange {
        if per_row <= 1 {
            return Arrange::default();
        }
        let hints = match (self.hints, &self.doc) {
            (Some(h), _) => h,
            (None, Some(doc)) => {
                let info = doc.info();
                *self.hints.insert((info.cover_alone(), info.right_to_left()))
            }
            (None, None) => (false, false),
        };
        Arrange { per_row, cover: self.view.cover.unwrap_or(hints.0), r2l: self.view.r2l.unwrap_or(hints.1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{GAP, Layout};
    use reader_core::{Rect, Size};
    use std::sync::Arc;

    const VP: [f32; 2] = [1440.0, 800.0];
    const SCALE: f32 = 2.0;

    fn report() -> (Vec<Size>, View) {
        let mut sizes = vec![Size::new(794.0, 496.0); 25];
        sizes[24] = Size::new(2382.0, 1488.0);
        let mut v = View::new();
        (v.layout, v.scroll) = initial_view(Arc::new(sizes.clone()), Fit::Width, None, Arrange::default(), VP, SCALE);
        (v.placed, v.viewport) = (true, VP);
        v.apply_scroll(VP, SCALE);
        (sizes, v)
    }

    fn shown(v: &View, i: usize) -> Rect {
        let r = v.layout.page_rect(i);
        Rect::from_xywh(r.x0 - v.scroll[0], r.y0 - v.scroll[1], r.width(), r.height())
    }

    fn centred(v: &View, i: usize) -> bool {
        let r = shown(v, i);
        ((r.x0 + r.x1) * 0.5 - VP[0] * 0.5).abs() < 1.0
    }

    #[test]
    fn fit_width_fits_the_page_in_view_not_the_widest() {
        let (sizes, v) = report();
        let z = (VP[0] - 2.0 * GAP) / 794.0;
        assert!((v.zoom() - z).abs() < 0.01, "{} (the widest page's fit is 0.59)", v.zoom());
        assert!(v.layout.width > 2.5 * VP[0], "{}", v.layout.width);
        assert!(centred(&v, 0), "{:?} scrolled {:?}", shown(&v, 0), v.scroll);
        let mut p = View::new();
        (p.layout, p.scroll) = initial_view(Arc::new(vec![sizes[0]; 25]), Fit::Width, None, Arrange::default(), VP, SCALE);
        (p.placed, p.viewport) = (true, VP);
        p.apply_scroll(VP, SCALE);
        let before = shown(&p, 0);
        p.set_sizes(Arc::new(sizes), VP, SCALE);
        assert_eq!((p.zoom(), shown(&p, 0)), (v.zoom(), before));
        let mut phone = vec![Size::new(400.0, 800.0); 12];
        phone[5] = Size::new(800.0, 400.0);
        let (l, s) = initial_view(Arc::new(phone), Fit::Width, None, Arrange::default(), VP, SCALE);
        assert!((l.page_rect(0).width() - (VP[0] - 2.0 * GAP)).abs() < 2.0, "{:?}", l.page_rect(0));
        assert_eq!(s[0], ((l.width - VP[0]) * 0.5 * SCALE).round() / SCALE);
    }

    #[test]
    fn scrolling_past_a_wider_page_keeps_zoom_and_place() {
        let (_, mut v) = report();
        let (zoom, x) = (v.zoom(), v.scroll[0]);
        let end = ((v.layout.height - VP[1]) * SCALE).round() / SCALE;
        while v.scroll[1] < end {
            let y = v.scroll[1];
            v.pan([0.0, 100.0], false, VP, SCALE);
            assert_eq!((v.zoom(), v.scroll[0]), (zoom, x));
            assert_eq!(v.scroll[1], (y + 100.0).min(end));
        }
        let wide = shown(&v, 24);
        assert!(wide.x0 < 0.0 && wide.x1 > VP[0] && centred(&v, 24), "{wide:?}");
    }

    #[test]
    fn a_crop_fits_a_close_up_and_undo_fits_back() {
        let (mut sizes, mut v) = report();
        v.go_to(24, None, VP, SCALE);
        let zoom = v.zoom();
        assert_eq!(v.current_page(VP), 24);
        let at = shown(&v, 24);
        v.relay(Arc::new(sizes.clone()), |p| p, VP, SCALE);
        assert_eq!((v.zoom(), shown(&v, 24)), (zoom, at));
        sizes[3] = Size::new(300.0, 200.0);
        v.relay(Arc::new(sizes.clone()), |p| p, VP, SCALE);
        assert_eq!((v.zoom(), shown(&v, 24)), (zoom, at));
        sizes[3] = Size::new(794.0, 496.0);
        v.relay(Arc::new(sizes.clone()), |p| p, VP, SCALE);
        let full = sizes[24];
        sizes[24] = Size::new(99.0, 130.0);
        v.relay(Arc::new(sizes.clone()), |p| p, VP, SCALE);
        let r = shown(&v, 24);
        assert!((v.zoom() - (VP[1] - 2.0 * GAP) / 130.0).abs() < 0.02, "{}", v.zoom());
        assert!(r.y0 >= 0.0 && r.y1 <= VP[1] && r.height() > VP[1] * 0.9 && centred(&v, 24), "{r:?}");
        sizes[24] = full;
        v.relay(Arc::new(sizes), |p| p, VP, SCALE);
        let r = shown(&v, 24);
        assert!((v.zoom() - (VP[0] - 2.0 * GAP) / 2382.0).abs() < 0.01, "{}", v.zoom());
        assert!((r.y0 - GAP).abs() < 1.0 && centred(&v, 24) && r.x0 >= 0.0, "{r:?}");
    }

    #[test]
    fn short_landscape_pages_start_on_page_1_at_top() {
        let tall_vp = [390.0, 900.0];
        let sizes = Arc::new(vec![Size::new(794.0, 496.0); 5]);
        let mut v = View::new();
        v.layout = Layout::new(sizes, 1.0, tall_vp, SCALE);
        v.placed = true;
        v.viewport = tall_vp;
        v.scroll = [0.0, 0.0];
        assert_eq!(v.current_page(tall_vp), 0, "fresh open at top must report page 1 (index 0)");
        let row_h = v.layout.row_bottoms[0] - v.layout.row_tops[0];
        v.scroll[1] = v.layout.row_tops[0] + row_h * 0.6;
        assert_eq!(v.current_page(tall_vp), 1, "scrolling past half of page 1 advances to page 2");
    }
}