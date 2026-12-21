//! Standalone, embeddable Rune PDF viewer widget (`reader-rune-view`).
//!
//! Works identically on native Desktop (macOS, Linux, Windows) and Web/WASM
//! (`wasm32-unknown-unknown`), with optional GPU page compositing (`feature = "gpu"`) and
//! automatic CPU-tile fallback.
//!
//! ## Quick start
//!
//! ```ignore
//! use reader_rune_view::{PdfCompositor, PdfView, PdfViewEvent, PdfViewTheme};
//! use rune::{AppSpec, Cx, El, Tx, col};
//!
//! struct MyApp {
//!     pdf: PdfView,
//!     theme: PdfViewTheme,
//! }
//!
//! fn render(app: &MyApp, cx: &mut Cx<MyApp>) -> El {
//!     col().w_full().h_full().child(
//!         reader_rune_view::view(app, |s: &MyApp| &s.pdf, |s: &mut MyApp| &mut s.pdf)
//!             .theme(&app.theme)
//!             .reduced_motion(cx.is_reduced_motion())
//!             .on_event(|_s, ev, _tx| {
//!                 if let PdfViewEvent::PageChanged { page, page_count } = ev {
//!                     println!("Page {}/{page_count}", page + 1);
//!                 }
//!             })
//!             .build(),
//!     )
//! }
//! ```

pub mod background;
pub mod gpu;
pub use reader_view_core::layout;
pub mod nav;
pub mod render;
pub mod theme;
pub mod tiles;
pub mod view;
pub mod widget;

pub use gpu::{GpuConfig, GpuHeadlessMode, GpuHost, NoOverlays, Overlay, Overlays, PageCompositor, PdfCompositor};
pub use layout::{Arrange, GAP, LABEL, Layout, MAX_ZOOM, MIN_ZOOM};
pub use nav::{History, Nav, Spot};
pub use theme::{PageShadow, PdfViewTheme};
pub use tiles::Shown;
pub use view::{BAR_REVEAL, BAR_STRIP, BAR_W, BAR_W_HOT, BarTrack, EXIT, Fit, Flip, Gesture, MOVE, Place, RETURN, Restore, Search, SearchMsg, View, VisKey};
pub use widget::{DEFAULT_RENDER_BUDGET, GpuPagePlacement, PdfView, PdfViewBuilder, PdfViewEvent, view};

#[doc(hidden)]
pub use reader_core;
#[doc(hidden)]
pub use rune;