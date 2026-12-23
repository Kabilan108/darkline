//! Figures' images saved as files beside the output (`<name>_images/image-12.png`, by the image's
//! object; `inline-p3-1.png` for one inline in page 3's content), through `reader-ops`' image
//! extraction: JPEG and JPEG 2000 as stored, anything else as PNG. Named by what they are, not by
//! which page got to them first (pages are read in parallel): the same each run.

use crate::ImageWriter;
use reader_core::{CancelToken, Document, Error, ErrorKind, PixelRect, Rect, RenderRequest};
use reader_ops::inspect::{ExtractMode, Inspector, PixelData};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

mod drawings;
pub(crate) mod equations;
pub use drawings::DrawingPage;

/// Images smaller than this on their longer side are icons and rules, not figures.
const MIN_PIXELS: u32 = 32;

pub struct ImageFiles<'a> {
    insp: &'a Inspector,
    /// Where the files go.
    dir: PathBuf,
    /// How the output refers to `dir` (relative to the output's folder).
    href: String,
    /// Each image saved once, by id, even when drawn on many pages.
    saved: Mutex<HashSet<String>>,
    /// The bounds pass alone can't identify stencils or collapsed placements.
    skip_overlays: Mutex<HashSet<usize>>,
    errors: Mutex<Vec<String>>,
}

impl<'a> ImageFiles<'a> {
    /// Save into `dir` (made when the first image is saved); the output refers to it as `href`.
    pub fn new(insp: &'a Inspector, dir: impl Into<PathBuf>, href: impl Into<String>) -> Self {
        let href = href.into();
        // Stripping the output folder from itself leaves an empty relative path.
        let href = if href.is_empty() { ".".to_string() } else { href };
        Self { insp, dir: dir.into(), href, saved: Mutex::new(HashSet::new()), skip_overlays: Mutex::new(HashSet::new()), errors: Mutex::new(Vec::new()) }
    }

    /// Files that couldn't be written.
    pub fn errors(&self) -> Vec<String> {
        self.errors.lock().unwrap().clone()
    }
}

fn png(w: u32, h: u32, channels: u8, data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(match channels {
        1 => png::ColorType::Grayscale,
        2 => png::ColorType::GrayscaleAlpha,
        3 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    });
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut wr = e.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(data).map_err(|e| e.to_string())?;
    wr.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

// Use the same umask as the other images. Replacing the directory entry keeps an
// old link from redirecting the write. Generated images don't need a disk sync.
fn save_drawing(dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = reader_ops::pdf::durable::temp_beside(dest, "drawing");
    let mut file = std::fs::File::create_new(&tmp)?;
    let result = file.write_all(bytes);
    drop(file);
    let result = result.and_then(|_| std::fs::rename(&tmp, dest));
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

impl ImageFiles<'_> {
    fn crop(&self, doc: &Document, page: usize, rect: Rect, name: String, overlay: bool, cancel: &CancelToken) -> reader_core::Result<Option<String>> {
        if cancel.is_cancelled() {
            return Err(Error::cancelled());
        }
        // Draw only this region, at 180 dpi for small labels and scripts. Don't cache a whole
        // page's display list for a single use.
        let scale = 2.5_f32.min(2048.0 / rect.width().max(rect.height()));
        let (x, y) = (rect.x0 * scale, rect.y0 * scale);
        let w = (rect.width() * scale + x.fract()).ceil() as u32;
        let h = (rect.height() * scale + y.fract()).ceil() as u32;
        let region = PixelRect::new(x as u32, y as u32, w, h);
        let req = RenderRequest { region: Some(region), display_list: false, annotations: false, ..RenderRequest::page(page, scale) };
        let bmp = match doc.render_complete(&req, cancel) {
            Ok(b) => b,
            Err(e) if e.kind == ErrorKind::Cancelled => return Err(e),
            // A crop is optional. Never publish a partial one or turn a renderer
            // limit into a file error that prevents saving the Markdown.
            Err(_) => return Ok(None),
        };
        if bmp.data.as_chunks::<4>().0.iter().all(|&[r, g, b, _]| r.min(g).min(b) >= 250) {
            return Ok(None);
        }
        // An opaque image can paint over the text. A solid rectangle
        // inside the crop's four-point margin has no visible labels.
        if overlay {
            let pad = (4.0 * scale).ceil() as usize + 1;
            let (w, h) = (bmp.width as usize, bmp.height as usize);
            let pixels = bmp.data.as_chunks::<4>().0;
            if w <= 2 * pad || h <= 2 * pad || pixels.chunks_exact(w).skip(pad).take(h - 2 * pad)
                .all(|row| row[pad..w - pad].iter().all(|px| *px == pixels[pad * w + pad])) {
                return Ok(None);
            }
        }
        let dest = self.dir.join(&name);
        let bytes = png(bmp.width, bmp.height, 4, &bmp.data);
        if cancel.is_cancelled() {
            return Err(Error::cancelled());
        }
        let written = bytes.and_then(|b| {
            std::fs::create_dir_all(&self.dir).and_then(|_| save_drawing(&dest, &b)).map_err(|e| e.to_string())
        });
        match written {
            Ok(()) => Ok(Some(format!("{}/{name}", self.href.trim_end_matches('/')))),
            Err(e) => {
                self.errors.lock().unwrap().push(format!("{}: {e}", dest.display()));
                Ok(None)
            }
        }
    }
}

impl ImageWriter for ImageFiles<'_> {
    fn page_drawings(&self, doc: &Document, layout: &DrawingPage, captions: &[Rect], cancel: &CancelToken) -> reader_core::Result<Vec<(usize, Rect, String)>> {
        let page = layout.page;
        let mixed = layout.labelled_above(captions) && !self.skip_overlays.lock().unwrap().contains(&page);
        let bounds = match self.insp.drawing_bounds(page, cancel) {
            Ok(bounds) if mixed || bounds.paths.iter().any(|p| p.curve_or_diagonal) => bounds,
            Err(e) if e.kind == ErrorKind::Cancelled => return Err(e),
            _ => return Ok(Vec::new()),
        };
        let mut saved = Vec::new();
        for drawings::Crop { caption: k, rect, overlay } in drawings::find(layout, bounds, captions, mixed) {
            let name = format!("drawing-p{}-{}.png", page + 1, k + 1);
            if let Some(path) = self.crop(doc, page, rect, name, overlay, cancel)? {
                saved.push((k, rect, path));
            }
        }
        Ok(saved)
    }

    fn equation_image(&self, doc: &Document, page: usize, index: usize, rect: Rect, cancel: &CancelToken) -> reader_core::Result<Option<String>> {
        self.crop(doc, page, rect, format!("equation-p{}-{}.png", page + 1, index + 1), false, cancel)
    }

    fn page_images(&self, page: usize) -> Vec<(Rect, String)> {
        // The page's own images, each read here: whether one is linked mustn't depend on another
        // page having saved it yet. The first page to an image writes its file.
        let Ok(mut r) = self.insp.page_images(page, Some(ExtractMode::Original), &Mutex::new(HashSet::new())) else { return Vec::new() };
        if r.images.iter().any(|i| i.stencil || i.masked) || r.placements.iter().any(|p| {
            let [a, b, _, d] = p.quad;
            (b[0] - a[0]) * (d[1] - a[1]) == (b[1] - a[1]) * (d[0] - a[0])
        }) {
            self.skip_overlays.lock().unwrap().insert(page);
        }
        let big: HashSet<String> = r.images.iter().filter(|i| i.width.max(i.height) >= MIN_PIXELS).map(|i| i.id.clone()).collect();
        let mut links: HashMap<String, String> = HashMap::new();
        for (id, px) in std::mem::take(&mut r.pixels) {
            if !big.contains(&id) {
                continue;
            }
            let ext = match &px {
                PixelData::Encoded { ext, .. } => ext,
                PixelData::Raw { .. } => "png",
            };
            let name = match id.split_once(' ') {
                Some((obj, "0")) => format!("image-{obj}.{ext}"),
                Some((obj, generation)) => format!("image-{obj}-{generation}.{ext}"),
                None => format!("{id}.{ext}"),
            };
            if self.saved.lock().unwrap().insert(id.clone()) {
                let bytes = match px {
                    PixelData::Encoded { bytes, .. } => Ok(bytes),
                    PixelData::Raw { width, height, channels, data } => png(width, height, channels, &data),
                };
                let written = bytes.and_then(|b| std::fs::create_dir_all(&self.dir).and_then(|_| std::fs::write(self.dir.join(&name), b)).map_err(|e| e.to_string()));
                if let Err(e) = written {
                    self.errors.lock().unwrap().push(format!("{}: {e}", self.dir.join(&name).display()));
                    continue;
                }
            }
            links.insert(id, format!("{}/{name}", self.href.trim_end_matches('/')));
        }
        r.placements
            .iter()
            .filter_map(|p| {
                let [x0, y0, x1, y1] = p.bbox;
                links.get(&p.image).map(|path| (Rect::new(x0, y0, x1, y1), path.clone()))
            })
            .collect()
    }
}
