//! Reading mode's pictures, the owner's ask: figures side by side, and a viewer that steps
//! through all of them.
//!
//! A run of figures with no words between them (each with its caption, or one caption under them
//! all) is set as one justified row of tiles, as Google Photos and Flickr set a gallery: each
//! keeps its shape, a row fills the column at about nine lines' height, a last row that would
//! stretch past half again that keeps it. A tile, or any figure, opens the image viewer, the
//! lightbox Apple Books, Kindle, the Wikipedia app and Medium share: the whole window, the picture
//! fitted on a dark ground, its caption and place ("Image 3 of 17 · page 5"), the document's
//! other pictures in reading order a key or a press away (as the Wikipedia app's gallery), zoom
//! and pan (Rune Kit's Preview: a pinch, ⌘+ and ⌘−, a double-click), Save image…, Copy image and
//! Show on page. It opens and closes in one frame; Esc gives focus back to the tile.

use super::{Block, Row};
use crate::app::App;
use reader_core::{CancelToken, Document, Rect, RenderRequest};
use reader_export::{FigureRef, Pass};
use reader_i18n::t;
use reader_ops::inspect::{ExtractMode, ImageInfo, Inspector, PageImageHit, PixelData, hit_in};
use rune::{Color, El, FileDialogOptions, Pixels, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, ImageZoom, Kit, Preview};
use rune_theme_opencode::icons as ic;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use rune::time::Instant;
use std::time::Duration;

// ---- Tiles ----

/// A run of figures shown together (`reader_export::figure_runs`), by rows from its first
/// figure's: each figure's and its own caption's, a caption under them all, and whether its tiles
/// start at the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub figures: Vec<(usize, Option<usize>)>,
    pub shared: Option<usize>,
    pub rtl: bool,
}

impl Run {
    /// The run with its first figure at row `n`: its rows in the column.
    pub fn at(&self, n: usize) -> Run {
        Run { figures: self.figures.iter().map(|&(f, c)| (n + f, c.map(|c| n + c))).collect(), shared: self.shared.map(|s| n + s), rtl: self.rtl }
    }
}

/// Where a row stands among figures, set as its window lands (`place_runs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum At {
    /// The first figure of a run of two or more: the run is drawn here.
    First(Run),
    /// A later figure of a run, or a caption in it: drawn with the first.
    Inside,
    /// Anything else (a page's marker between a run's figures too: it still shows).
    #[default]
    Alone,
}

/// A window's rows (its flow's blocks, in order) placed in its flow's figure runs.
pub fn place_runs(rows: &mut [Row], runs: &[reader_export::FigureRun]) {
    for run in runs {
        let first = run.figures[0].0;
        let members = run.figures.iter().flat_map(|&(f, c)| [Some(f), c]).flatten().chain(run.shared);
        for i in members.filter(|&i| i != first) {
            if let Some(r) = rows.get_mut(i) {
                r.at = At::Inside;
            }
        }
        if let Some(r) = rows.get_mut(first) {
            let off = |i: usize| i - first;
            r.at = At::First(Run { figures: run.figures.iter().map(|&(f, c)| (off(f), c.map(off))).collect(), shared: run.shared.map(off), rtl: run.rtl });
        }
    }
}

fn figure(r: &Row) -> bool {
    matches!(r.block.block, Block::Figure { .. }) && r.block.region.is_some()
}

fn caption(r: &Row) -> bool {
    matches!(r.block.block, Block::Caption(_))
}

fn page(r: &Row) -> bool {
    matches!(r.block.block, Block::Page { .. })
}

/// Which way the document reads around row `i`: the words after it, else before (a figure's own
/// text is its alt, "Figure", whatever the language).
pub fn direction_near(rows: &[Row], i: usize) -> rune::Direction {
    let words = |x: &&Row| !figure(x) && !page(x) && !x.text.trim().is_empty();
    rows[i..].iter().find(words).or_else(|| rows[..i].iter().rev().find(words)).map_or(rune::Direction::Ltr, |x| super::view::direction(&x.text))
}

// ---- The viewer ----

/// The image viewer, over the active tab's reading mode, plus page-view image hit cache and
/// copy/save status feedback.
#[derive(Default)]
pub struct Viewer {
    pub open: Option<Open>,
    pub zoom: ImageZoom,
    rx: Option<Receiver<Msg>>,
    tx: Option<Sender<Msg>>,
    /// Cached page-space image placements per `(doc_id, layer_gen, page)` for instant page
    /// right-click hit-testing (metadata and bounds only; pixels are never decoded here).
    page_hits: HashMap<(u64, u64, usize), Arc<Vec<PageImageHit>>>,
    /// Brief confirmation pill in page view (`Copied`, `Saved`) cleared after 3 seconds.
    page_said: Option<(String, Instant)>,
    /// Persistent error pill in page view when saving an image fails (DESIGN.md: errors).
    page_error: Option<String>,
}

/// The picture open.
pub struct Open {
    /// Its place among the document's figures, once they're known.
    pub at: Option<usize>,
    pub fig: FigureRef,
    /// The tile that opened it (focus goes back there).
    pub from: String,
    /// The document reads right to left: the arrows step the other way.
    pub rtl: bool,
    /// Opened from the keyboard: focus goes back to the tile with its ring.
    keys: bool,
    /// What's shown: the column's region at first, then the picture at the screen's scale.
    pub px: Pixels,
    /// Its pixels (RGBA) and size, for Copy image; its size at 100% in points.
    rgba: Option<(Arc<Vec<u8>>, u32, u32)>,
    pub natural: [f32; 2],
    /// Which drawing is wanted (an older one coming in late is dropped).
    want: u64,
    /// A word for a moment: saved, copied, or why not.
    said: Option<(String, Instant)>,
}

enum Msg {
    /// The document's figures (its id), in reading order.
    All(u64, Vec<FigureRef>),
    Drawn { want: u64, rgba: Vec<u8>, w: u32, h: u32, natural: [f32; 2] },
    Said(String),
    #[cfg(not(target_arch = "wasm32"))]
    PageSaved(bool),
}

/// Cap on raw image decoding for clipboard PNG copy so huge scans fall back to bounded rendering.
#[cfg(target_arch = "wasm32")]
const MAX_COPY_RAW_PIXELS: u64 = 4096 * 4096;
#[cfg(not(target_arch = "wasm32"))]
const MAX_COPY_RAW_PIXELS: u64 = 8192 * 8192;

/// The one image a figure is, from the open document (edits, layers, and browser memory included;
/// none when it's drawn or several).
fn image_of(doc: &Document, fig: &FigureRef) -> Option<(ImageInfo, PixelData)> {
    let insp = Inspector::from_document(doc)?;
    insp.figure_image(fig.page, [fig.rect.x0, fig.rect.y0, fig.rect.x1, fig.rect.y1]).ok().flatten()
}

/// Decoded samples (gray, gray and alpha, RGB, RGBA) as RGBA.
fn rgba(channels: u8, data: &[u8]) -> Vec<u8> {
    let n = channels.max(1) as usize;
    data.chunks_exact(n)
        .flat_map(|p| match n {
            1 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[0], p[0], p[1]],
            3 => [p[0], p[1], p[2], 255],
            _ => [p[0], p[1], p[2], p[3]],
        })
        .collect()
}

fn png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    png_at(w, h, rgba, None)
}

/// PNG recording `dpi` (across, down) when given: a paste (`edit::picture`) places it at that size.
fn png_at(w: u32, h: u32, rgba: &[u8], dpi: Option<[f32; 2]>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let ppm = |d: f32| Some((d / 0.0254).round()).filter(|p| p.is_finite() && *p >= 1.0).map(|p| p as u32);
    if let Some([x, y]) = dpi
        && let (Some(xppu), Some(yppu)) = (ppm(x), ppm(y))
    {
        enc.set_pixel_dims(Some(png::PixelDimensions { xppu, yppu, unit: png::Unit::Meter }));
    }
    enc.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(out)
}

/// Page region `r` drawn `scale` times its page size (its longer side 8192 pixels at most).
fn render_rect(doc: &Document, page: usize, r: Rect, scale: f32) -> Option<reader_core::Bitmap> {
    let scale = scale.min(8192.0 / r.width().max(r.height()).max(1.0)).max(0.5);
    let px = |v: f32| (v * scale).round().max(0.0) as u32;
    let mut req = RenderRequest::page(page, scale).threads(std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) as u16);
    req.region = Some(reader_core::PixelRect { x: px(r.x0), y: px(r.y0), w: px(r.width()).max(1), h: px(r.height()).max(1) });
    doc.render_complete(&req, &CancelToken::new()).ok()
}

fn save_dialog_options(stem: &str, ordinal: usize, ext: &str) -> FileDialogOptions {
    let base = t::image_file_name(stem.to_string(), ordinal.to_string());
    let base = base.trim();
    FileDialogOptions {
        title: t::image_save().trim_end_matches('…').trim_end().into(),
        file_name: Some(format!("{base}.{ext}")),
        ..Default::default()
    }
    .filter(ext.to_uppercase(), &[ext])
}

/// Encode image bytes for Save image…: original JPEG/JP2 as stored, decoded raw pixels as PNG, or
/// the rendered page region at 300 dpi as PNG.
fn save_image_bytes(doc: &Document, page: usize, rect: Rect, single: Option<PixelData>) -> Option<Vec<u8>> {
    match single {
        Some(PixelData::Encoded { bytes, .. }) => Some(bytes),
        Some(PixelData::Raw { width, height, channels, data }) => png(width, height, &rgba(channels, &data)),
        None => render_rect(doc, page, rect, 300.0 / 72.0).and_then(|b| png(b.width, b.height, &b.data)),
    }
}

fn channel_of(v: &mut Viewer) -> Sender<Msg> {
    if v.tx.is_none() {
        let (tx, rx) = channel();
        v.tx = Some(tx);
        v.rx = Some(rx);
    }
    v.tx.clone().expect("tx")
}

/// Draw the picture open for a `view` (points) at screen `scale`: the image itself, its pixels as
/// decoded, when the figure is one image and they're stored decoded; else its region at the
/// image's own resolution, or twice the fit's (room to zoom in), at the screen's scale.
fn draw(s: &mut App) {
    let Some(doc) = s.tab().and_then(|t| t.doc.clone()) else { return };
    let (view, scale) = (s.viewport, s.scale.max(1.0));
    let tx = channel_of(&mut s.viewer);
    let Some(o) = s.viewer.open.as_mut() else { return };
    o.want += 1;
    let (want, fig) = (o.want, o.fig.clone());
    let wake = crate::ocr::wake;
    let _ = crate::background::spawn("image-view", move || {
        let r = fig.rect;
        let fit = ((view[0] - 96.0) / r.width().max(1.0)).min((view[1] - 160.0) / r.height().max(1.0)).max(0.1);
        let (rgba_, w, h, natural) = match image_of(&doc, &fig) {
            Some((_, PixelData::Raw { width, height, channels, data })) => (rgba(channels, &data), width, height, [width as f32 / scale, height as f32 / scale]),
            single => {
                let own = single.map(|(info, _)| info.width as f32 / r.width().max(1.0));
                let Some(b) = render_rect(&doc, fig.page, r, own.unwrap_or(fit * scale * 2.0).max(fit * scale)) else { return };
                let natural = [b.width as f32 / scale, b.height as f32 / scale];
                (b.data, b.width, b.height, natural)
            }
        };
        let _ = tx.send(Msg::Drawn { want, rgba: rgba_, w, h, natural });
        wake();
    });
}

/// The document's figures, read once on a worker for the counter and the steps.
fn ask_all(s: &mut App) {
    let Some(tab) = s.tab_mut() else { return };
    if tab.reading.figures.is_some() || tab.reading.figures_asked {
        return;
    }
    let Some(doc) = tab.doc.clone() else { return };
    tab.reading.figures_asked = true;
    let pass = tab.reading.pass.clone();
    let tx = channel_of(&mut s.viewer);
    let wake = crate::ocr::wake;
    let _ = crate::background::spawn("figures", move || {
        let cancel = CancelToken::new();
        let Some(pass) = pass.or_else(|| Pass::sample(&doc, &cancel).ok().map(Arc::new)) else { return };
        if let Ok(all) = reader_export::figures(&doc, &pass, &cancel) {
            let _ = tx.send(Msg::All(doc.id(), all));
            wake();
        }
    });
}

/// Its place in the document's list: the same page, the nearest box.
fn place(all: &[FigureRef], fig: &FigureRef) -> Option<usize> {
    let d = |f: &FigureRef| (f.rect.x0 - fig.rect.x0).abs() + (f.rect.y0 - fig.rect.y0).abs();
    all.iter().enumerate().filter(|(_, f)| f.page == fig.page).min_by(|a, b| d(a.1).total_cmp(&d(b.1))).filter(|(_, f)| d(f) < 8.0).map(|(i, _)| i)
}

/// Open the figure of row `key` (a tile's press or Return).
pub fn open(s: &mut App, key: &str, tx: &mut Tx) {
    let Some(tab) = s.tab() else { return };
    let r = &tab.reading;
    let Some(i) = r.rows.iter().position(|x| x.key == key) else { return };
    let row = &r.rows[i];
    let (Block::Figure { alt, .. }, Some((page, rect))) = (&row.block.block, row.block.region) else { return };
    // Its caption: the next one past the figures beside it.
    let cap = r.rows[i + 1..].iter().find(|x| !figure(x)).filter(|x| caption(x)).map(|x| x.text.clone());
    let rtl = direction_near(&r.rows, i) == rune::Direction::Rtl;
    let fig = FigureRef { page, rect, alt: alt.clone(), caption: cap };
    let at = r.figures.as_ref().and_then(|all| place(all, &fig));
    let px = r.regions.get(key).map(|g| g.px.clone()).unwrap_or_default();
    let natural = [rect.width(), rect.height()];
    s.viewer.zoom.reset();
    s.viewer.open = Some(Open { at, fig, from: format!("tile-{key}"), rtl, keys: tx.by_keys(), px, rgba: None, natural, want: 0, said: None });
    // The viewer takes the keyboard at once (it's a modal).
    tx.instant();
    tx.focus_when_shown(rune_kit::image_zoom::KEY, false);
    ask_all(s);
    draw(s);
}

/// Go to figure `to` of the document's list.
fn go(s: &mut App, to: usize) {
    let Some(all) = s.tab().and_then(|t| t.reading.figures.clone()) else { return };
    let Some(fig) = all.get(to).cloned() else { return };
    let Some(o) = s.viewer.open.as_mut() else { return };
    if o.at == Some(to) {
        return;
    }
    // The column's drawing while the screen's comes, if it has this one.
    let key = s.tabs.get(s.active).and_then(|t| t.reading.rows.iter().find(|x| x.block.region.is_some_and(|(p, b)| p == fig.page && (b.x0 - fig.rect.x0).abs() + (b.y0 - fig.rect.y0).abs() < 8.0)).map(|x| x.key.clone()));
    let px = key.as_ref().and_then(|k| s.tabs.get(s.active).and_then(|t| t.reading.regions.get(k)).map(|g| g.px.clone()));
    let o = s.viewer.open.as_mut().expect("open");
    o.at = Some(to);
    o.natural = [fig.rect.width(), fig.rect.height()];
    o.fig = fig;
    o.px = px.unwrap_or_default();
    o.rgba = None;
    if let Some(k) = key {
        o.from = format!("tile-{k}");
    }
    s.viewer.zoom.reset();
    draw(s);
}

/// Steps through the document's pictures in reading order: `by` 1 the next, -1 the one before.
pub fn step(s: &mut App, by: isize) {
    let (Some(o), Some(n)) = (s.viewer.open.as_ref(), s.tab().and_then(|t| t.reading.figures.as_ref()).map(|a| a.len())) else { return };
    let Some(at) = o.at else { return };
    let to = at as isize + by;
    if (0..n as isize).contains(&to) {
        go(s, to as usize);
    }
}

/// ← and →: in reading order, mirrored where the document reads right to left.
pub fn left(s: &mut App) {
    let rtl = s.viewer.open.as_ref().is_some_and(|o| o.rtl);
    step(s, if rtl { 1 } else { -1 });
}

pub fn right(s: &mut App) {
    let rtl = s.viewer.open.as_ref().is_some_and(|o| o.rtl);
    step(s, if rtl { -1 } else { 1 });
}

pub fn first(s: &mut App) {
    go(s, 0);
}

pub fn last(s: &mut App) {
    if let Some(n) = s.tab().and_then(|t| t.reading.figures.as_ref()).map(|a| a.len()) {
        go(s, n.saturating_sub(1));
    }
}

/// Esc or the close button: focus back on the tile of the picture shown (the one that opened it,
/// or the one stepped to when it's in the column), as a pressed screen-reader button gives none.
pub fn close(s: &mut App, tx: &mut Tx) {
    if let Some(o) = s.viewer.open.take() {
        tx.focus(o.from, o.keys);
    }
    tx.instant();
}

pub fn zoom_in(s: &mut App, tx: &mut Tx) {
    s.viewer.zoom.zoom_in(tx);
}

pub fn zoom_out(s: &mut App, tx: &mut Tx) {
    s.viewer.zoom.zoom_out(tx);
}

pub fn fit(s: &mut App, tx: &mut Tx) {
    s.viewer.zoom.fit(tx);
}

/// Show on page: out of the viewer and reading mode, on the figure's page.
pub fn show_on_page(s: &mut App, tx: &mut Tx) {
    let Some(o) = s.viewer.open.take() else { return };
    tx.instant();
    let key = o.from.trim_start_matches("tile-").to_string();
    super::show_on_page(s, &key);
}

fn say(o: &mut Open, words: String) {
    o.said = Some((words, Instant::now()));
}

/// Copy image: the picture as shown, at the screen's scale, as PNG.
pub fn copy(s: &mut App, tx: &mut Tx) {
    let Some(o) = s.viewer.open.as_mut() else { return };
    let Some((data, w, h)) = o.rgba.clone() else { return };
    let Some(bytes) = png(w, h, &data) else { return };
    if put(s, bytes, tx)
        && let Some(o) = s.viewer.open.as_mut()
    {
        say(o, t::image_copied().to_string());
    }
}

/// PNG `bytes` on the clipboard, and kept for a paste (`edit::picture::remember`).
fn put(s: &mut App, bytes: Vec<u8>, tx: &mut Tx) -> bool {
    let bytes = Arc::new(bytes);
    let Some(image) = rune::ClipboardImage::from_png(bytes.to_vec()) else { return false };
    crate::edit::picture::remember(s, bytes.clone());
    tx.copy_rich_then(rune::ClipboardContent::default().with_image(image), move |s: &mut App, done, _tx| {
        // Superseded is a newer copy, which the clipboard holds: only a write turned down counts.
        if matches!(done, Err(rune::CopyError::Failed(_))) {
            crate::edit::picture::refused(s, &bytes);
        }
    });
    true
}

/// Save image…: the image itself in its own format (JPEG, JPEG 2000) when the figure is one, as
/// PNG when it's stored decoded; else its region as PNG at full resolution (300 dpi).
pub fn save(s: &mut App, tx: &mut Tx) {
    let Some(doc) = s.tab().and_then(|t| t.doc.clone()) else { return };
    let Some(o) = s.viewer.open.as_ref() else { return };
    let fig = o.fig.clone();
    let n = o.at.map_or(1, |i| i + 1);
    let single = image_of(&doc, &fig).map(|(_, px)| px);
    let ext = match &single {
        Some(PixelData::Encoded { ext, .. }) => *ext,
        _ => "png",
    };
    let stem = s.tab().and_then(|t| t.path.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let options = save_dialog_options(&stem, n, ext);
    let back = channel_of(&mut s.viewer);
    crate::files::ask_save(tx, options, move |_: &mut App, target, _tx| {
        tracing::debug!("image: save to {}", crate::files::name(&target));
        let _ = crate::background::spawn("save-image", move || {
            let bytes = save_image_bytes(&doc, fig.page, fig.rect, single);
            let ok = bytes.is_some_and(|b| crate::files::write(&target, &b).map_err(|e| tracing::warn!("image: can't save {}: {e}", crate::files::name(&target))).is_ok());
            tracing::debug!("image: saved {} ({ok})", crate::files::name(&target));
            let _ = back.send(Msg::Said(if ok { t::image_saved() } else { t::image_save_failed() }.to_string()));
            crate::ocr::wake();
        });
    });
}

// ---- Page-view image context menu actions ----

/// Topmost visible image drawn at page-space `pt` on 0-based `page` of the active tab.
/// Placements are cached per `(doc_id, layer_gen, page)` without decoding pixel buffers.
pub fn hit_at(s: &mut App, page: usize, pt: [f32; 2]) -> Option<PageImageHit> {
    hit_in(&hits(s, page)?, pt).cloned()
}

/// The images drawn on 0-based `page` of the active tab, cached as [`hit_at`] says.
pub fn hits(s: &mut App, page: usize) -> Option<Arc<Vec<PageImageHit>>> {
    let doc = s.tab()?.doc.clone()?;
    let key = (doc.id(), doc.layer_generation(), page);
    let hits = if let Some(cached) = s.viewer.page_hits.get(&key) {
        cached.clone()
    } else {
        let insp = Inspector::from_document(&doc)?;
        let list = Arc::new(insp.page_image_hits(page).ok()?);
        s.viewer.page_hits.retain(|k, _| k.0 == key.0 && k.1 == key.1);
        if s.viewer.page_hits.len() >= 8 {
            s.viewer.page_hits.clear();
        }
        s.viewer.page_hits.insert(key, list.clone());
        list
    };
    Some(hits)
}

/// Extract the original embedded image bytes/pixels when the hit is an unclipped raster image,
/// or `None` to fall back to full-resolution region rendering.
pub fn page_image_save_source(doc: &Document, hit: &PageImageHit) -> Option<PixelData> {
    if hit.clipped || hit.info.stencil {
        return None;
    }
    let insp = Inspector::from_document(doc)?;
    insp.extract_image(hit.page, &hit.info.id, ExtractMode::Original, None).ok().flatten().map(|(_, px)| px)
}

/// Produce PNG bytes for `hit` as shown on the page (for clipboard copy): upright unclipped
/// rasters use their decoded pixels directly; rotated, flipped, clipped, stencil, or oversized
/// images render the visible region at native resolution.
pub fn page_image_png(doc: &Document, hit: &PageImageHit, scale: f32) -> Option<Vec<u8>> {
    if !hit.clipped
        && hit.upright
        && !hit.info.stencil
        && u64::from(hit.info.width) * u64::from(hit.info.height) <= MAX_COPY_RAW_PIXELS
        && let Some(insp) = Inspector::from_document(doc)
        && let Ok(Some((_, PixelData::Raw { width, height, channels, data }))) = insp.extract_image(hit.page, &hit.info.id, ExtractMode::Decoded, Some(MAX_COPY_RAW_PIXELS))
    {
        // Its resolution on the page, so a paste is the size it was here.
        let b = hit.visible_bbox;
        let dpi = [width as f32 * 72.0 / (b[2] - b[0]), height as f32 * 72.0 / (b[3] - b[1])];
        return png_at(width, height, &rgba(channels, &data), Some(dpi));
    }
    let r = Rect::new(hit.visible_bbox[0], hit.visible_bbox[1], hit.visible_bbox[2], hit.visible_bbox[3]);
    let dpi_scale = hit.placement.dpi[0].max(hit.placement.dpi[1]) / 72.0;
    let render_scale = dpi_scale.max(scale.max(1.0) * 2.0).max(300.0 / 72.0);
    let b = render_rect(doc, hit.page, r, render_scale)?;
    // `render_rect` may lower the scale: the bitmap's own width says what it was.
    png_at(b.width, b.height, &b.data, Some([b.width as f32 * 72.0 / r.width().max(1.0), b.height as f32 * 72.0 / r.height().max(1.0)]))
}

/// Copy `hit` onto the clipboard as PNG (runs inside the menu-click user gesture so browser
/// Clipboard API activation succeeds on wasm32).
pub fn copy_page_image(s: &mut App, hit: &PageImageHit, tx: &mut Tx) -> bool {
    let Some(doc) = s.tab().and_then(|t| t.doc.clone()) else { return false };
    let scale = s.scale.max(1.0);
    let Some(bytes) = page_image_png(&doc, hit, scale) else { return false };
    if !put(s, bytes, tx) {
        return false;
    }
    s.viewer.page_error = None;
    s.viewer.page_said = Some((t::image_copied().to_string(), Instant::now()));
    true
}

/// Record the result of saving an image from page view.
fn page_save_done(s: &mut App, ok: bool) {
    if ok {
        s.viewer.page_error = None;
        s.viewer.page_said = Some((t::image_saved().to_string(), Instant::now()));
    } else {
        s.viewer.page_said = None;
        s.viewer.page_error = Some(t::image_save_failed().to_string());
    }
}

/// Save `hit` through the platform save dialog (or browser save picker / download on wasm32):
/// writes the original embedded JPEG/JP2 when unclipped, or PNG otherwise.
pub fn save_page_image(s: &mut App, hit: &PageImageHit, tx: &mut Tx) {
    let Some(doc) = s.tab().and_then(|t| t.doc.clone()) else { return };
    let stem = s.tab().and_then(|t| t.path.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let single = page_image_save_source(&doc, hit);
    let ext = match &single {
        Some(PixelData::Encoded { ext, .. }) => *ext,
        _ => "png",
    };
    let options = save_dialog_options(&stem, hit.ordinal, ext);
    let page = hit.page;
    let rect = Rect::new(hit.visible_bbox[0], hit.visible_bbox[1], hit.visible_bbox[2], hit.visible_bbox[3]);
    #[cfg(not(target_arch = "wasm32"))]
    let back = channel_of(&mut s.viewer);
    crate::files::ask_save(tx, options, move |s: &mut App, target, _tx| {
        tracing::debug!("page image: save to {}", crate::files::name(&target));
        #[cfg(target_arch = "wasm32")]
        {
            match save_image_bytes(&doc, page, rect, single) {
                Some(bytes) => crate::files::write_then(&target, &bytes, |s, res| {
                    page_save_done(s, res.is_ok());
                }),
                None => page_save_done(s, false),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = s;
            let _ = crate::background::spawn("save-image", move || {
                let bytes = save_image_bytes(&doc, page, rect, single);
                let ok = bytes.is_some_and(|b| crate::files::write(&target, &b).map_err(|e| tracing::warn!("image: can't save {}: {e}", crate::files::name(&target))).is_ok());
                tracing::debug!("page image: saved {} ({ok})", crate::files::name(&target));
                let _ = back.send(Msg::PageSaved(ok));
                crate::ocr::wake();
            });
        }
    });
}

/// Neutral confirmation pill in page view (`Copied`, `Saved`).
pub fn pill(s: &App) -> Option<String> {
    if s.viewer.open.is_some() {
        return None;
    }
    s.viewer.page_said.as_ref().map(|(w, _)| w.clone())
}

fn dismiss_page_error(s: &mut App) {
    s.viewer.page_error = None;
}

/// Persistent error pill in page view when saving an image fails (DESIGN.md: errors).
pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    if s.viewer.open.is_some() {
        return None;
    }
    let title = s.viewer.page_error.clone()?;
    Some(crate::chrome::error_pill(
        crate::chrome::Failed { key: "page-image-error", title, about: None, fix: None, details: None, close: dismiss_page_error },
        k,
    ))
}

/// The viewer's messages, and its zoom's glide.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = s.viewer.zoom.poll(tx.clock(), tx);
    let msgs: Vec<Msg> = s.viewer.rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
    for m in msgs {
        changed = true;
        match m {
            Msg::All(doc, all) => {
                let all = Arc::new(all);
                for tab in s.tabs.iter_mut().filter(|t| t.doc.as_ref().is_some_and(|d| d.id() == doc)) {
                    tab.reading.figures = Some(all.clone());
                }
                if let Some(o) = s.viewer.open.as_mut().filter(|o| o.at.is_none()) {
                    o.at = place(&all, &o.fig);
                }
            }
            Msg::Drawn { want, rgba, w, h, natural } => {
                if let Some(o) = s.viewer.open.as_mut().filter(|o| o.want == want) {
                    let px = Pixels::new();
                    px.set(w, h, rgba.clone());
                    o.px = px;
                    o.rgba = Some((Arc::new(rgba), w, h));
                    o.natural = natural;
                }
            }
            Msg::Said(words) => {
                if let Some(o) = s.viewer.open.as_mut() {
                    say(o, words);
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            Msg::PageSaved(ok) => {
                page_save_done(s, ok);
            }
        }
    }
    const SAID: Duration = Duration::from_secs(3);
    if let Some(o) = s.viewer.open.as_mut()
        && let Some((_, at)) = &o.said
    {
        match SAID.checked_sub(at.elapsed()) {
            Some(left) => tx.wake_after(left),
            None => {
                o.said = None;
                changed = true;
            }
        }
    }
    if let Some((_, at)) = &s.viewer.page_said {
        match SAID.checked_sub(at.elapsed()) {
            Some(left) => tx.wake_after(left),
            None => {
                s.viewer.page_said = None;
                changed = true;
            }
        }
    }
    changed
}

/// The viewer, over everything: Rune Kit's Preview (the picture, zoom and pan, its zoom bar)
/// on a dark ground, with the picture's place and caption above and its steps beside it.
pub fn layer(s: &App, window: Option<[f32; 2]>, insets: rune::ChromeInsets, reduced_motion: bool, layer: &mut Vec<El>) {
    let Some(o) = s.viewer.open.as_ref() else { return };
    // Dark whatever the theme, as every lightbox: the kit's dark controls on it.
    let k: &Kit = crate::chrome::kit(true);
    let window = window.unwrap_or(s.viewport);
    let all = s.tab().and_then(|t| t.reading.figures.clone());
    let n = all.as_ref().map(|a| a.len());
    let place = match (o.at, n) {
        (Some(at), Some(n)) => t::image_position((at + 1).to_string(), n.to_string(), (o.fig.page + 1).to_string()).to_string(),
        _ => t::page_n(o.fig.page + 1).to_string(),
    };
    let words = o.fig.caption.clone().or_else(|| Some(o.fig.alt.clone()).filter(|a| !a.trim().is_empty() && a != "Figure"));
    let name = words.as_ref().map_or(place.clone(), |w| format!("{place}, {w}"));
    let picture = el().key("image-view-picture").pixels(&o.px).fill(Color::WHITE).label(name.clone()).role("img");
    let fg = Color::WHITE.alpha(0.94);
    let dim = Color::WHITE.alpha(0.7);
    let preview = Preview::new(|s: &mut App| &mut s.viewer.zoom, o.natural, picture)
        .on_close(close)
        .icons(&ic::MINUS, &ic::PLUS)
        .labels(t::zoom_out(), t::image_fit(), t::zoom_in(), t::close())
        .build(&s.viewer.zoom, k, window, reduced_motion);
    // Its place and caption, and what can be done with it, across the top.
    let tool = |label: &str, glyph: &'static rune::Icon, keys: String, f: fn(&mut App, &mut Tx)| {
        IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(label.to_string()).help(label.to_string()).shortcut(keys).on_press(f).build(k)
    };
    let said = o.said.as_ref().map(|(w, _)| text(w.clone()).font(k.ty.small).color(dim));
    let top = row()
        .key("image-view-top")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        // Clear of the window's own controls (macOS's traffic lights, Windows' caption buttons).
        .pl(16.0f32.max(insets.leading + 8.0))
        .pr(16.0f32.max(insets.trailing + 8.0))
        .py(12.0)
        .gap(12.0)
        .center_y()
        .child(
            col().grow(1.0).shrink().min_w(0.0).gap(2.0)
                .child(text(place).font(k.ty.small_medium).color(fg))
                // The caption in its own direction, as reading mode sets each paragraph's (an
                // English caption in an Arabic window started with its full stop).
                .children(words.map(|w| {
                    let dir = super::view::direction(&w);
                    text(w).font(k.ty.small).color(dim).wrap().max_lines(2).dir(dir)
                }))
                .children(said),
        )
        .child(Button::new(t::reading_show_on_page().to_string()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(show_on_page).build(k))
        .child(tool(t::image_copy(), &ic::COPY, crate::keymap::label("image-copy"), copy))
        .child(tool(t::image_save().trim_end_matches('…').trim_end(), &ic::DOWNLOAD, crate::keymap::label("image-save"), save));
    // The steps at the window's sides: before at the start, after at the end (mirrored right to
    // left), shown only where there's one to go to (DESIGN.md: no greyed-out buttons).
    let (prev, next) = (o.at.is_some_and(|a| a > 0), o.at.zip(n).is_some_and(|(a, n)| a + 1 < n));
    let side = |glyph: &'static rune::Icon, label: String, f: fn(&mut App, &mut Tx), left: bool| {
        IconButton::new(glyph).variant(IconButtonVariant::Ghost).control_size(ControlSize::Large).label(label.clone()).help(label).on_press(f).build(k)
            .pin(if left { Some(8.0) } else { None }, Some(window[1] / 2.0 - 16.0), if left { None } else { Some(8.0) }, None)
    };
    let back = |s: &mut App, _: &mut Tx| step(s, -1);
    let ahead = |s: &mut App, _: &mut Tx| step(s, 1);
    let (l, r) = if o.rtl { ((next, &ic::CHEVRON_LEFT, t::image_next(), ahead as fn(&mut App, &mut Tx)), (prev, &ic::CHEVRON_RIGHT, t::image_previous(), back as fn(&mut App, &mut Tx))) } else { ((prev, &ic::CHEVRON_LEFT, t::image_previous(), back as fn(&mut App, &mut Tx)), (next, &ic::CHEVRON_RIGHT, t::image_next(), ahead as fn(&mut App, &mut Tx))) };
    let root = preview
        .role("dialog")
        .label(name)
        .focus_return(o.from.clone())
        .child(top)
        .children(l.0.then(|| side(l.1, l.2.to_string(), l.3, true)))
        .children(r.0.then(|| side(r.1, r.2.to_string(), r.3, false)));
    layer.push(el().key("image-view").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(Color::BLACK.alpha(0.92)).child(root));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own_menu::Open as MenuOpen;
    use reader_core::Point;
    use rune::Tx;

    // Minimal valid 4x4 baseline JPEG (red) so desktop tests need no extra dev-dependency.
    const SAMPLE_JPG: &[u8] = &[
        255,216,255,224,0,16,74,70,73,70,0,1,1,0,0,1,0,1,0,0,255,219,0,67,0,3,2,2,3,2,2,3,3,3,3,4,3,3,4,5,8,5,5,4,4,5,10,7,7,6,8,12,10,12,12,11,10,11,11,13,14,18,16,13,14,17,14,11,11,16,22,16,17,19,20,21,21,21,12,15,23,24,22,20,24,18,20,21,20,255,219,0,67,1,3,4,4,5,4,5,9,5,5,9,20,13,11,13,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,20,255,192,0,17,8,0,4,0,4,3,1,34,0,2,17,1,3,17,1,255,196,0,31,0,0,1,5,1,1,1,1,1,1,0,0,0,0,0,0,0,0,1,2,3,4,5,6,7,8,9,10,11,255,196,0,181,16,0,2,1,3,3,2,4,3,5,5,4,4,0,0,1,125,1,2,3,0,4,17,5,18,33,49,65,6,19,81,97,7,34,113,20,50,129,145,161,8,35,66,177,193,21,82,209,240,36,51,98,114,130,9,10,22,23,24,25,26,37,38,39,40,41,42,52,53,54,55,56,57,58,67,68,69,70,71,72,73,74,83,84,85,86,87,88,89,90,99,100,101,102,103,104,105,106,115,116,117,118,119,120,121,122,131,132,133,134,135,136,137,138,146,147,148,149,150,151,152,153,154,162,163,164,165,166,167,168,169,170,178,179,180,181,182,183,184,185,186,194,195,196,197,198,199,200,201,202,210,211,212,213,214,215,216,217,218,225,226,227,228,229,230,231,232,233,234,241,242,243,244,245,246,247,248,249,250,255,196,0,31,1,0,3,1,1,1,1,1,1,1,1,1,0,0,0,0,0,0,1,2,3,4,5,6,7,8,9,10,11,255,196,0,181,17,0,2,1,2,4,4,3,4,7,5,4,4,0,1,2,119,0,1,2,3,17,4,5,33,49,6,18,65,81,7,97,113,19,34,50,129,8,20,66,145,161,177,193,9,35,51,82,240,21,98,114,209,10,22,36,52,225,37,241,23,24,25,26,38,39,40,41,42,53,54,55,56,57,58,67,68,69,70,71,72,73,74,83,84,85,86,87,88,89,90,99,100,101,102,103,104,105,106,115,116,117,118,119,120,121,122,130,131,132,133,134,135,136,137,138,146,147,148,149,150,151,152,153,154,162,163,164,165,166,167,168,169,170,178,179,180,181,182,183,184,185,186,194,195,196,197,198,199,200,201,202,210,211,212,213,214,215,216,217,218,226,227,228,229,230,231,232,233,234,242,243,244,245,246,247,248,249,250,255,218,0,12,3,1,0,2,17,3,17,0,63,0,225,40,162,138,252,112,254,219,63,255,217,
    ];

    fn image_pdf(rotate: i32) -> (Vec<u8>, Vec<u8>) {
        let jpg = SAMPLE_JPG.to_vec();
        let im_header = format!(
            "<< /Type /XObject /Subtype /Image /Width 4 /Height 4 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpg.len()
        );
        let mut im_obj = im_header.into_bytes();
        im_obj.extend_from_slice(&jpg);
        im_obj.extend_from_slice(b"\nendstream");

        let content = b"BT /F1 16 Tf 40 440 Td (Hello sample text) Tj ET\nq 180 0 0 120 60 220 cm /Im1 Do Q\n";
        let mut c_obj = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        c_obj.extend_from_slice(content);
        c_obj.extend_from_slice(b"\nendstream");

        let rot = if rotate != 0 { format!(" /Rotate {rotate}") } else { String::new() };
        let objs: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 500]{rot} /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 6 0 R >> >> /Contents 4 0 R >>"
            )
            .into_bytes(),
            c_obj,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
            im_obj,
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::with_capacity(objs.len());
        for (i, body) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        (out, jpg)
    }

    fn open_temp(app: &mut App, tag: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("reader-page-img-ctx-{tag}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("sample.pdf");
        std::fs::write(&path, bytes).unwrap();
        app.viewport = [1180.0, 860.0];
        app.canvas = app.viewport;
        app.open_path(path.clone());
        path
    }

    #[cfg(feature = "fs")]
    #[test]
    fn page_context_menu_shows_and_dispatches_copy_and_save_image() {
        let (pdf, jpg) = image_pdf(0);
        let mut app = crate::app::init_headless();
        let path = open_temp(&mut app, "upright", &pdf);

        // Zoom and scroll so viewport-local -> scrolled content -> page coordinates are exercised.
        app.set_zoom(1.75, None);
        app.pan(0.0, -40.0);

        let (local_hit, local_miss) = {
            let tab = app.tab().unwrap();
            let hit_v = tab.view.layout.to_view(0, Point::new(150.0, 220.0));
            let miss_v = tab.view.layout.to_view(0, Point::new(20.0, 20.0));
            (
                (hit_v.x - tab.view.scroll[0], hit_v.y - tab.view.scroll[1]),
                (miss_v.x - tab.view.scroll[0], miss_v.y - tab.view.scroll[1]),
            )
        };

        // Right-clicking outside the image must not show image actions.
        let mut tx = Tx::default();
        crate::chrome::page_menu_at(&mut app, local_miss, 100.0, 100.0, &mut tx);
        let menu = app.own_menu.as_ref().expect("page menu on blank area");
        assert!(!menu.has_item("copy-image"));
        assert!(!menu.has_item("save-image"));

        // Right-clicking inside the image shows Copy image and Save image… alongside page actions.
        crate::chrome::page_menu_at(&mut app, local_hit, 200.0, 200.0, &mut tx);
        let menu = app.own_menu.as_ref().expect("page menu on image");
        assert!(menu.has_item("copy-image"));
        assert!(menu.has_item("save-image"));
        assert!(menu.has_item("select-all"));

        // Dispatch Copy image: closes menu, sets Copied pill, no error pill.
        let mut tx = Tx::default();
        assert!(MenuOpen::select(&mut app, "copy-image", &mut tx));
        assert!(app.own_menu.is_none());
        assert_eq!(pill(&app).as_deref(), Some(t::image_copied()));
        assert!(app.viewer.page_error.is_none());

        // Verify exact PNG and original JPEG byte generation for the hit.
        let doc = app.tab().unwrap().doc.clone().unwrap();
        let hit = hit_at(&mut app, 0, [150.0, 220.0]).expect("hit inside image");
        let png_bytes = page_image_png(&doc, &hit, 1.0).expect("png bytes");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let save_src = page_image_save_source(&doc, &hit);
        let saved = save_image_bytes(&doc, hit.page, Rect::new(hit.visible_bbox[0], hit.visible_bbox[1], hit.visible_bbox[2], hit.visible_bbox[3]), save_src).expect("save bytes");
        assert_eq!(saved, jpg);

        // Active text selection must not be overridden by image actions.
        app.select_all();
        assert!(crate::export::has_selection(&app));
        let mut tx = Tx::default();
        crate::chrome::page_menu_at(&mut app, local_hit, 200.0, 200.0, &mut tx);
        let sel_menu = app.own_menu.as_ref().expect("selection menu");
        assert!(!sel_menu.has_item("copy-image"));
        assert!(!sel_menu.has_item("save-image"));

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[cfg(feature = "fs")]
    #[test]
    fn page_context_menu_handles_rotated_page_image_copy_and_save() {
        let (pdf, jpg) = image_pdf(90);
        let mut app = crate::app::init_headless();
        let path = open_temp(&mut app, "rot90", &pdf);

        // On /Rotate 90, PDF [60..240, 220..340] maps to page space [220..340, 60..240].
        let local_hit = {
            let tab = app.tab().unwrap();
            let v = tab.view.layout.to_view(0, Point::new(280.0, 150.0));
            (v.x - tab.view.scroll[0], v.y - tab.view.scroll[1])
        };
        let mut tx = Tx::default();
        crate::chrome::page_menu_at(&mut app, local_hit, 240.0, 240.0, &mut tx);
        let menu = app.own_menu.as_ref().expect("rotated page menu");
        assert!(menu.has_item("copy-image"));
        assert!(menu.has_item("save-image"));

        // Rotated page Copy image renders the upright visual orientation as PNG, while Save keeps original JPEG.
        let doc = app.tab().unwrap().doc.clone().unwrap();
        let hit = hit_at(&mut app, 0, [280.0, 150.0]).expect("hit on rotated page");
        assert!(!hit.upright);
        let png_bytes = page_image_png(&doc, &hit, 1.0).expect("rotated png");
        assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let save_src = page_image_save_source(&doc, &hit);
        let saved = save_image_bytes(&doc, hit.page, Rect::new(hit.visible_bbox[0], hit.visible_bbox[1], hit.visible_bbox[2], hit.visible_bbox[3]), save_src).expect("saved jpeg");
        assert_eq!(saved, jpg);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}