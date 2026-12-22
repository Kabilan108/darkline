//! Tiles as the views ask for them. A tile scrolled away from and back to while it was drawn
//! never came: its render was told to cancel, and the second `want` skipped it as in flight.
//! And a tile's pixels are the page's: an image enlarged without interpolation took the source
//! column beside the right one along a page-wide row, where a tile's shorter row didn't (a
//! one-pixel seam at a tile's edge on a slide's banner at 250%).

use reader_core::{Backend, Bitmap, CancelToken, DocInfo, Document, Error, OutlineItem, PageContent, PageRenderer, PixelRect, Rasterizer, RenderRequest, Result, Size, TileJob, TileKey, Transform};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Renders {
    started: AtomicUsize,
    drawing: AtomicUsize,
    most_at_once: AtomicUsize,
}

/// A page whose first render, once started, waits for the test to let it go; a render told to
/// cancel meanwhile then ends as the engine's do.
struct Held {
    renders: Arc<Renders>,
    started: Mutex<Sender<()>>,
    go: Mutex<Receiver<()>>,
}

impl Backend for Held {
    fn name(&self) -> &'static str {
        "test"
    }
    fn page_count(&self) -> usize {
        1
    }
    fn page_size(&self, _page: usize) -> Result<Size> {
        Ok(Size { w: 64.0, h: 64.0 })
    }
    fn info(&self) -> DocInfo {
        DocInfo::default()
    }
    fn outline(&self) -> Vec<OutlineItem> {
        Vec::new()
    }
    fn content(&self, _page: usize) -> Result<PageContent> {
        Ok(PageContent::default())
    }
    fn rasterizer(&self) -> &dyn Rasterizer {
        self
    }
}

impl Rasterizer for Held {
    fn render(&self, req: &RenderRequest, cancel: &CancelToken) -> Result<Bitmap> {
        let r = &self.renders;
        let now = r.drawing.fetch_add(1, Ordering::SeqCst) + 1;
        r.most_at_once.fetch_max(now, Ordering::SeqCst);
        if r.started.fetch_add(1, Ordering::SeqCst) == 0 {
            self.started.lock().unwrap().send(()).unwrap();
            self.go.lock().unwrap().recv().unwrap();
        }
        r.drawing.fetch_sub(1, Ordering::SeqCst);
        if cancel.is_cancelled() {
            return Err(Error::cancelled());
        }
        Ok(Bitmap { width: 64, height: 64, data: vec![255; 64 * 64 * 4], page_to_pixel: Transform::scale(req.scale), truncated: false, provisional: false })
    }
}

#[test]
fn a_tile_scrolled_away_from_and_back_to_while_drawn_comes() {
    let (started, on_start) = channel();
    let (go, wait) = channel();
    let renders = Arc::new(Renders::default());
    let doc = Document::from_backend(Box::new(Held { renders: renders.clone(), started: Mutex::new(started), go: Mutex::new(wait) }));
    // Two workers: one is free to take the tile again while the first still draws it.
    let renderer = PageRenderer::new(2, 64 << 20);
    let key = TileKey::tile(doc.id(), 0, 1.0, 0, 0);
    let wanted = || vec![TileJob { doc: doc.clone(), key }];
    renderer.want(wanted());
    on_start.recv_timeout(Duration::from_secs(10)).expect("the tile wasn't drawn");
    // Scrolled away (its render is told to cancel) and back, before that render noticed.
    renderer.want(Vec::new());
    renderer.want(wanted());
    go.send(()).unwrap();
    assert!(renderer.wait_idle(Duration::from_secs(10)), "still busy");
    assert!(renderer.get(&key).is_some(), "the tile never came");
    assert_eq!(renders.started.load(Ordering::SeqCst), 2, "drawn again once, after the cancelled render");
    assert_eq!(renders.most_at_once.load(Ordering::SeqCst), 1, "drawn twice at once");
}

/// A 960 x 4 pt page filled by a 1280 x 1 gray image without interpolation, its columns
/// alternately black and white, drawn 959.99992 pt wide (a slide's banner: just under 1.875
/// device pixels a column at 250%).
fn banner() -> Vec<u8> {
    let columns: Vec<u8> = (0..1280u32).map(|i| if i.is_multiple_of(2) { 0 } else { 255 }).collect();
    let content = "q 959.99992 0 0 4 0 0 cm /Im Do Q";
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 960 4] /Resources << /XObject << /Im 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()).into_bytes(),
    ];
    let mut image = format!("<< /Type /XObject /Subtype /Image /Width 1280 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n", columns.len()).into_bytes();
    image.extend_from_slice(&columns);
    image.extend_from_slice(b"\nendstream");
    objs.push(image);
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[test]
fn an_enlarged_images_columns_are_the_same_in_a_tile_and_the_page() {
    let doc = Document::from_bytes(banner(), None).unwrap();
    let req = RenderRequest::page(0, 2.5);
    let page = doc.render(&req, &CancelToken::new()).unwrap();
    let (w, h) = (page.width, page.height);
    assert_eq!(w, 2400);
    let cancel = CancelToken::new();
    for x0 in (0..w).step_by(512) {
        let tile = doc.render(&req.region(PixelRect::new(x0, 0, 512.min(w - x0), h)), &cancel).unwrap();
        for y in 0..h {
            for x in 0..tile.width {
                let (a, b) = (page.data[((y * w + x0 + x) * 4) as usize], tile.data[((y * tile.width + x) * 4) as usize]);
                assert_eq!(a, b, "column {} row {y}: {a} on the page, {b} in the tile", x0 + x);
            }
        }
    }
    // Each pixel shows the source column under its centre (959.99992 pt is 2399.9998 pixels).
    let scale = 959.99992 * 2.5 / 1280.0;
    for x in 0..w {
        let column = ((x as f64 + 0.5) / scale).floor() as u32;
        let want = if column.is_multiple_of(2) { 0 } else { 255 };
        assert_eq!(page.data[(x * 4) as usize], want, "column {x} shows source column {column}");
    }
}