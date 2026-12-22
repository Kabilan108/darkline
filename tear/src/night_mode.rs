//! Switch page colours independently in a desktop tab and on a phone sharing the same PDF.
//! The planted regression looks up a daylight preview after switching to night.
//!
//! In both colours and at whole and fractional zooms, every step also draws two pages the way the
//! views do (the page, its tiles from the display list, the phone's page, and with
//! READER_TEAR_GPU=1 the GPU's scene): images placed edge to edge, also each clipped to its own
//! rectangle, show no lighter line where they meet (#642), and a luminosity soft mask whose group
//! has no /CS fades as the same mask with one does (#643), and an enlarged image with /Interpolate
//! whose soft mask has none draws as the same picture whose mask has it (#660). --bug-name plants
//! one of the faults in the file instead: `seams-antialiased-clip` clips the images to rectangles
//! drawn as paths (a point mid-edge), which clip antialiased as every rectangle did before #642;
//! `mask-dropped` leaves the second bar's mask out, as a mask without /CS was before #643;
//! `mask-nearest` takes /Interpolate off the first picture, which then enlarges its mask with
//! nearest-neighbour as every mask without /Interpolate was before #660; `edges-thick` gives the
//! fourth framed image a tiny shear that bypasses rectilinear grid-fitting, reproducing the
//! thickened edge pixel of #667.
use crate::common;
use reader_core::{Bitmap, CancelToken, Document, PageTheme, PixelRect, RenderRequest, TileKey, display::ListOptions};
use reader_desktop::{app::App, tab::Tab, tiles};
use reader_mobile_view::MobileView;
use reader_rune_view::{Layout, View};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "night-mode";
const BUG: &str = "daylight-preview";
const SEAMS_BUG: &str = "seams-antialiased-clip";
const MASK_BUG: &str = "mask-dropped";
const NEAREST_BUG: &str = "mask-nearest";
const EDGES_BUG: &str = "edges-thick";
const VIEWPORT: [f32; 2] = [320., 320.];
/// The pages `pages` adds for #642, #643, #660 and #667.
const SEAMS_PAGE: usize = 3;
const MASK_PAGE: usize = 4;
const PICTURES_PAGE: usize = 5;
const EDGES_PAGE: usize = 6;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Action {
    Desktop(bool),
    Phone(bool),
    SystemDark(bool),
    /// Percent.
    Zoom(u16),
    ReopenPhone,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct Model {
    desktop: bool,
    phone: bool,
    system: bool,
}

struct Suite;
impl Test for Suite {
    type State = Model;
    type Action = Action;
    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Night pages: independent desktop and mobile switches, cached tiles and previews, text, photos, scans and byte-identical saves".into()),
            max_steps: Some(12),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }
    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, Suite)
    }
    fn state(&self) -> Model {
        Model::default()
    }
    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        use Action::*;
        vec![
            Choice::exact(Desktop(!w.state.desktop)).weight(4),
            Choice::exact(Phone(!w.state.phone)).weight(3),
            Choice::exact(SystemDark(!w.state.system)),
            Choice::exact(Zoom(100)),
            Choice::exact(Zoom(200)),
            Choice::exact(Zoom(164)),
            Choice::exact(Zoom(258)),
            Choice::exact(ReopenPhone),
        ]
    }
    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        match action {
            Action::Desktop(on) => w.state.desktop = on,
            Action::Phone(on) => w.state.phone = on,
            Action::SystemDark(on) => w.state.system = on,
            Action::ReopenPhone => w.state.phone = false,
            Action::Zoom(_) => {}
        }
        w.send(HOST, (action, *w.state));
        Ok(())
    }
}

// Keep Rune state on its trial thread and finish dropping it before the next trial starts.
struct Runner {
    tx: Sender<(Action, Model)>,
    rx: Receiver<Result<(), String>>,
    thread: std::thread::JoinHandle<()>,
}

impl Host for Suite {
    type App = Runner;
    type Action = (Action, Model);
    type Reply = ();
    type Snap = ();
    fn open(&self, ctx: &HostCtx) -> Result<Runner, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let bug = ctx.bug.as_deref() == Some(BUG);
        let plant = ctx.bug.clone().filter(|b| [SEAMS_BUG, MASK_BUG, NEAREST_BUG, EDGES_BUG].contains(&b.as_str()));
        let (tx, requests) = channel();
        let (replies, rx) = channel();
        let thread = std::thread::Builder::new().name(HOST.into()).spawn(move || {
            // SAFETY: tear runs one trial at a time, as in desktop_ui.
            unsafe { std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs")) };
            reader_desktop::init_headless_process();
            let mut trial = match Trial::open(plant.as_deref()) {
                Ok(t) => t,
                Err(e) => {
                    let _ = replies.send(Err(e));
                    return;
                }
            };
            if replies.send(trial.check(Model::default(), false)).is_err() {
                return;
            }
            while let Ok((action, model)) = requests.recv() {
                let result = trial.apply(action).and_then(|_| trial.check(model, bug));
                if replies.send(result).is_err() {
                    break;
                }
            }
        }).map_err(|e| Failure::assert(HOST, e.to_string()))?;
        let runner = Runner { tx, rx, thread };
        runner.rx.recv().map_err(|e| Failure::assert(HOST, e.to_string()))?.map_err(|e| Failure::assert("night-mode/open", e))?;
        Ok(runner)
    }
    fn act(&self, r: &mut Runner, (action, model): Self::Action, _: &HostCtx) -> Result<(), Failure> {
        r.tx.send((action, model)).map_err(|e| Failure::assert(HOST, e.to_string()))?;
        r.rx.recv().map_err(|e| Failure::assert(HOST, e.to_string()))?.map_err(|e| Failure::assert("night-mode/property", format!("{action:?}: {e}")))
    }
    fn close(&self, r: Runner, _: &HostCtx) {
        drop(r.tx);
        let _ = r.thread.join();
    }
}

struct Trial {
    desktop: App,
    phone: MobileView,
    bytes: Vec<u8>,
    paper: u8,
}

impl Trial {
    fn open(plant: Option<&str>) -> Result<Self, String> {
        let bytes = pages(plant);
        let doc = Document::from_bytes(bytes.clone(), None).map_err(|e| e.to_string())?;
        let mut phone = MobileView::new();
        phone.open_document("book.pdf", doc.clone())?;
        let paper = phone.paper;
        let mut desktop = reader_desktop::app::init_headless();
        desktop.viewport = VIEWPORT;
        desktop.scale = 1.;
        let mut tab = Tab::new(1, "book.pdf".into());
        tab.view.viewport = VIEWPORT;
        tab.view.layout = Layout::new(doc.page_sizes().into(), 1., VIEWPORT, 1.);
        tab.view.placed = true;
        tab.doc = Some(doc);
        tab.second = Some(View::new());
        desktop.tabs.push(tab);
        let mut other = Tab::new(2, "other.pdf".into());
        other.doc = Some(Document::from_bytes(bytes.clone(), None).map_err(|e| e.to_string())?);
        desktop.tabs.push(other);
        Ok(Self { desktop, phone, bytes, paper })
    }

    fn apply(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Desktop(on) => self.desktop.set_dark_pages(0, on),
            Action::Phone(on) => self.phone.set_dark_pages(on),
            Action::SystemDark(on) => { self.phone.set_system_dark(on); }
            Action::ReopenPhone => self.phone.open_bytes("copy.pdf", self.bytes.clone())?,
            Action::Zoom(z) => self.desktop.set_zoom(f32::from(z) / 100., None),
        }
        Ok(())
    }

    fn check(&mut self, model: Model, bug: bool) -> Result<(), String> {
        let theme = if model.desktop { PageTheme::Night } else { PageTheme::Original };
        let tab = &self.desktop.tabs[0];
        if tab.view.page_theme != theme || tab.second.as_ref().map(|v| v.page_theme) != Some(theme)
            || self.desktop.tabs[1].view.page_theme != PageTheme::Original || tab.edit.dirty()
        {
            return Err(format!("desktop panes or other tab changed unexpectedly, wanted {theme:?} on the first tab only"));
        }
        if self.phone.dark_pages() != model.phone || self.phone.dark != model.system || self.phone.paper != self.paper || self.phone.dirty() {
            return Err("phone page colours, system appearance, reading paper or edit state diverged".into());
        }

        // Headless sync finishes the viewport. Return any pixels on loan to the renderer
        // so both previews and sharp tiles can be read through the same cache.
        tiles::sync(&mut self.desktop);
        tiles::let_go(&mut self.desktop);
        let tab = &self.desktop.tabs[0];
        let doc = tab.doc.as_ref().ok_or("desktop lost the document")?;
        let layout = &tab.view.layout;
        let preview = tiles::preview_key(layout, doc.id(), 0, doc.layer_generation());
        let sharp = TileKey::tile(doc.id(), 0, layout.zoom, 0, 0).with_layers(doc.layer_generation());
        for key in [preview, sharp] {
            let night = key.with_theme(PageTheme::Night);
            if key.theme != PageTheme::Original || key == night {
                return Err(format!("theme collision for {key:?}"));
            }
            let lookup = if bug && key == preview { key } else { key.with_theme(theme) };
            let tile = self.desktop.renderer.get(&lookup).ok_or_else(|| format!("missing {lookup:?}"))?;
            pixels(&tile.bitmap, theme).map_err(|e| format!("{lookup:?}: {e}"))?;
        }
        let list = doc.display_list(0, layout.zoom, ListOptions { theme, ..Default::default() }).ok_or("missing display list")?;
        if list.theme() != theme {
            return Err(format!("display list has {:?}, wanted {theme:?}", list.theme()));
        }

        let doc = self.phone.document().ok_or("phone lost the document")?;
        let cancel = CancelToken::new();
        let phone_theme = PageTheme::from_dark(self.phone.dark_pages());
        let request = RenderRequest { theme: phone_theme, ..RenderRequest::page(0, 1.) };
        // Leave off the last row to exercise CPU display-list replay even on this tiny page.
        let region = request.region(PixelRect::new(0, 0, 128, 63));
        pixels(&doc.render(&region, &cancel).map_err(|e| e.to_string())?, phone_theme)?;
        let scan = doc.render(&RenderRequest { page: 1, ..request }, &cancel).map_err(|e| e.to_string())?;
        contrast(&scan, phone_theme, 12, 100)?;
        let strips = doc.render(&RenderRequest { page: 2, ..request }, &cancel).map_err(|e| e.to_string())?;
        contrast(&strips, phone_theme, 12, 100)?;
        contrast(&strips, phone_theme, 40, 62)?;
        // An ordinary render of this same document must still use the file's colours.
        pixels(&doc.render(&RenderRequest::page(0, 1.), &cancel).map_err(|e| e.to_string())?, PageTheme::Original)?;
        if self.phone.save_bytes()? != self.bytes {
            return Err("a view change altered the saved bytes".into());
        }

        // The phone's pages, and the desktop's at its zoom: whole, in tiles from the display list
        // (a tile's edge across a join), and on the GPU.
        let phone = self.phone.document().ok_or("phone lost the document")?;
        let desktop = self.desktop.tabs[0].doc.as_ref().ok_or("desktop lost the document")?;
        let zoom = self.desktop.tabs[0].view.layout.zoom;
        for (who, doc, theme, scale) in [("phone", phone, phone_theme, 1.), ("desktop", desktop, theme, zoom)] {
            for (page, check) in [(SEAMS_PAGE, joins as fn(&[u8], u32, f32) -> Result<(), String>), (MASK_PAGE, fades), (PICTURES_PAGE, pictures), (EDGES_PAGE, edges)] {
                let request = RenderRequest { theme, ..RenderRequest::page(page, scale) };
                let whole = doc.render(&request, &cancel).map_err(|e| e.to_string())?;
                check(&whole.data, whole.width, scale).map_err(|e| format!("{who} page {} at {scale}, {theme:?}: {e}", page + 1))?;
                // The tile's edge on the middle join's pixel.
                let split = (58.6 * scale) as u32;
                let mut tiled = vec![0; whole.data.len()];
                for (x, w) in [(0, split), (split, whole.width - split)] {
                    let tile = doc.render(&request.region(PixelRect::new(x, 0, w, whole.height)), &cancel).map_err(|e| e.to_string())?;
                    if (tile.width, tile.height, tile.data.len()) != (w, whole.height, 4 * (w * whole.height) as usize) {
                        return Err(format!("{who} page {} at {scale}: a {w} x {} tile came back {} x {}", page + 1, whole.height, tile.width, tile.height));
                    }
                    for (row, line) in tile.data.chunks_exact(4 * tile.width as usize).enumerate() {
                        let at = 4 * (row * whole.width as usize + x as usize);
                        tiled[at..at + line.len()].copy_from_slice(line);
                    }
                }
                check(&tiled, whole.width, scale).map_err(|e| format!("{who} page {} at {scale} in tiles, {theme:?}: {e}", page + 1))?;
                if let Some(gpu) = page_gpu()? {
                    let (data, width) = gpu.lock().map_err(|_| "GPU poisoned")?.draw(doc, page, scale, theme)?;
                    check(&data, width, scale).map_err(|e| format!("{who} page {} at {scale} on the GPU, {theme:?}: {e}", page + 1))?;
                }
            }
        }
        Ok(())
    }
}

/// Page 4: four images of one gray placed edge to edge at x = 4 + 27.3 i (joins inside a pixel at
/// most zooms), above (top-down y 4..28) the same four each clipped to its own rectangle (y 36..60).
/// Both rows are drawn, alike, and every pixel across a row is the images' colour: no lighter line
/// where two meet.
fn joins(data: &[u8], width: u32, scale: f32) -> Result<(), String> {
    let s = f64::from(scale);
    let at = |x: u32, y: u32| &data[4 * (y * width + x) as usize..][..3];
    let (left, right) = ((4. * s).ceil() as u32 + 1, (113.2 * s).floor() as u32 - 1);
    let (paper, images) = (at(1, (16. * s) as u32), at(left + 2, (16. * s) as u32));
    if paper.iter().zip(images).all(|(a, b)| a.abs_diff(*b) < 20) {
        return Err(format!("the images aren't drawn: {images:?} on paper {paper:?}"));
    }
    for (row, top, bottom) in [("images", 4., 28.), ("clipped images", 36., 60.)] {
        let (y0, y1) = ((top * s).ceil() as u32 + 1, (bottom * s).floor() as u32 - 1);
        let inside = at(left + 2, (y0 + y1) / 2);
        if inside.iter().zip(images).any(|(a, b)| a.abs_diff(*b) > 2) {
            return Err(format!("{row} are {inside:?}, the images above {images:?}"));
        }
        for y in [y0, (y0 + y1) / 2, y1 - 1] {
            for x in left..right {
                let p = at(x, y);
                if p.iter().zip(inside).any(|(a, b)| a.abs_diff(*b) > 2) {
                    return Err(format!("{row}: {p:?} at x {:.1} pt where they're {inside:?}", f64::from(x) / s));
                }
            }
        }
    }
    Ok(())
}

/// Page 5: one red bar under a luminosity mask fading left to right whose group has /CS (top-down
/// y 8..28), another under the same mask without it (y 36..56). Both fade, alike.
fn fades(data: &[u8], width: u32, scale: f32) -> Result<(), String> {
    let s = f64::from(scale);
    let at = |x: f64, y: f64| &data[4 * ((y * s) as u32 * width + (x * s) as u32) as usize..][..3];
    for x in [10., 34., 64., 94., 118.] {
        let (with, without) = (at(x, 18.), at(x, 46.));
        if with.iter().zip(without).any(|(a, b)| a.abs_diff(*b) > 3) {
            return Err(format!("at x {x} pt the bar whose mask has no /CS is {without:?}, the other {with:?}"));
        }
    }
    let (faint, full) = (at(10., 46.), at(118., 46.));
    if faint.iter().zip(full).all(|(a, b)| a.abs_diff(*b) < 100) {
        return Err(format!("the bars don't fade: {faint:?} at the left end, {full:?} at the right"));
    }
    Ok(())
}

/// Page 6: a black image with /Interpolate true and its soft mask (a ring and four bars, 32 x 20
/// pixels) drawn 45 x 28 pt at x 4.3 (the mask without /Interpolate) and 68.3 (the mask with it),
/// top-down y 18..46: enlarged 1.4 to 3.6 times, both pictures alike. 64 pt apart, a whole number
/// of pixels at the views' zooms (in 64ths), so both sit on the same pixel phase.
fn pictures(data: &[u8], width: u32, scale: f32) -> Result<(), String> {
    let s = f64::from(scale);
    let at = |x: u32, y: u32| &data[4 * (y * width + x) as usize..][..3];
    let offset = (64. * s).round() as u32;
    let (paper, mut drawn, mut most) = (at(1, (2. * s) as u32), false, (0, 0, 0));
    for y in (18. * s) as u32..(46. * s) as u32 {
        for x in (4.3 * s) as u32..(49.3 * s) as u32 + 1 {
            let (left, right) = (at(x, y), at(x + offset, y));
            drawn |= left.iter().zip(paper).any(|(a, b)| a.abs_diff(*b) > 60);
            let d = left.iter().zip(right).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
            if d > most.0 {
                most = (d, x, y);
            }
        }
    }
    if !drawn {
        return Err(format!("the pictures aren't drawn on paper {paper:?}"));
    }
    let (d, x, y) = most;
    if d > 2 {
        return Err(format!("the picture whose mask has no /Interpolate is {:?} at ({:.1}, {:.1}) pt, the other {:?}", at(x, y), f64::from(x) / s, f64::from(y) / s, at(x + offset, y)));
    }
    Ok(())
}

/// Page 7: a 200 x 96 white RGB image with a 4-pixel red frame (1.00 pt when drawn at 50 x 24 pt),
/// placed four times at integer and fractional point origins (#667). Red-over-green chroma is 0 on
/// both light and dark paper and on the white interior, so every side's thickness measures alike in
/// Original and Night themes across CPU pages, tiles and GPU scenes.
fn edges(data: &[u8], width: u32, scale: f32) -> Result<(), String> {
    let s = f64::from(scale);
    let height = data.len() / (4 * width as usize);
    let chroma = |x: usize, y: usize| {
        let p = &data[4 * (y * width as usize + x)..][..3];
        f64::from(p[0].saturating_sub(p[1])) / 255.
    };
    let pad = (4. * s).ceil() as isize;
    for (i, (x_pt, y_pdf)) in [(12., 36.), (72.25, 36.25), (12.5, 4.5), (72.9, 4.9)].into_iter().enumerate() {
        let top_pt = 64. - (y_pdf + 24.);
        let bot_pt = 64. - y_pdf;
        let mid_x = ((x_pt + 25.) * s).round() as usize;
        let mid_y = ((top_pt + 12.) * s).round() as usize;
        for (side, center, vertical) in [
            ("top", top_pt * s, true),
            ("bottom", bot_pt * s, true),
            ("left", x_pt * s, false),
            ("right", (x_pt + 50.) * s, false),
        ] {
            let c = center.round() as isize;
            let limit = if vertical { height } else { width as usize } as isize;
            let lo = (c - pad).max(0) as usize;
            let hi = (c + pad).min(limit - 1) as usize;
            let ink: f64 = (lo..=hi).map(|p| if vertical { chroma(mid_x, p) } else { chroma(p, mid_y) }).sum();
            let thick = ink / s;
            if !(0.92..=1.10).contains(&thick) {
                return Err(format!("frame {i} {side} is {thick:.2} pt (expected ~1.00 pt)"));
            }
        }
    }
    Ok(())
}

/// The GPU renderer the views use (reader-render-gpu: the display list replayed by vello), for
/// trials run with READER_TEAR_GPU=1; one for the process.
struct PageGpu {
    gpu: reader_render_gpu::Gpu,
    renderer: reader_render_gpu::Renderer,
}

fn page_gpu() -> Result<Option<&'static Mutex<PageGpu>>, String> {
    static GPU: OnceLock<Result<Mutex<PageGpu>, String>> = OnceLock::new();
    if !crate::ink_materials::gpu_requested() {
        return Ok(None);
    }
    GPU.get_or_init(|| PageGpu::new().map(Mutex::new)).as_ref().map(Some).map_err(Clone::clone)
}

impl PageGpu {
    fn new() -> Result<Self, String> {
        use reader_render_gpu::wgpu;
        reader_desktop::rune::gpu::register_wgsl_compiler();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = crate::ink_materials::poll_once(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok_or("GPU adapter request didn't finish")?
            .map_err(|e| format!("no GPU adapter: {e}"))?;
        let (device, queue) = crate::ink_materials::poll_once(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .ok_or("GPU device request didn't finish")?
            .map_err(|e| format!("no GPU device: {e}"))?;
        let renderer = reader_render_gpu::Renderer::new(&device).map_err(|e| e.to_string())?;
        Ok(Self { gpu: reader_render_gpu::Gpu { device, queue, adapter: adapter.get_info().name }, renderer })
    }

    /// `page` drawn at `scale` over its paper, RGBA rows, and their width.
    fn draw(&mut self, doc: &Document, page: usize, scale: f32, theme: PageTheme) -> Result<(Vec<u8>, u32), String> {
        use reader_core::display::vello_cpu::{kurbo::Affine, peniko::Color};
        use reader_render_gpu::{PageScene, Placement, wgpu};
        let scene = PageScene::build_with(doc, page, scale, ListOptions { theme, ..Default::default() }).map_err(|e| e.to_string())?;
        let size = doc.page_size(page).map_err(|e| e.to_string())?;
        let (width, height) = RenderRequest::full_pixels(size, scale);
        let device = &self.gpu.device;
        let target = reader_render_gpu::target_texture(device, width, height);
        let view = target.create_view(&Default::default());
        let [r, g, b, a] = theme.paper();
        let placement = Placement { scene: &scene, transform: Affine::scale(f64::from(scale)), clip: None };
        self.renderer.render_complete(&self.gpu, &view, width, height, Color::from_rgba8(r, g, b, a), &[placement]).map_err(|e| e.to_string())?;
        let row = (width * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(row * height), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            target.size(),
        );
        self.gpu.queue.submit([encoder.finish()]);
        let (tx, rx) = channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let mapped = buffer.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        Ok((mapped.chunks(row as usize).flat_map(|r| &r[..(width * 4) as usize]).copied().collect(), width))
    }
}

// A 128 × 64 page: unpainted paper, a black H, black ink on a white fill, and an
// opaque RGB image covering half the page. Then a gray scan, and a cream scan in
// narrow bands with a transparent black diagram on top (including the hole in it). Then
// `joins`', `fades`' and `pictures`' pages, with `plant`'s fault if any.
fn pages(plant: Option<&str>) -> Vec<u8> {
    let stream = |dict: &str, s: &str| format!("<< {dict} /Length {} >>\nstream\n{s}\nendstream", s.len());
    let image = |space: &str, row: &str| stream(
        &format!("/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /{space} /BitsPerComponent 8 /Filter /ASCIIHexDecode"),
        &format!("{}>", row.repeat(8)),
    );
    common::pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 10 0 R 15 0 R 18 0 R 25 0 R 31 0 R] /Count 7 /MediaBox [0 0 128 64] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F 5 0 R >> /XObject << /Photo 6 0 R >> >> /Contents 7 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /Scan 8 0 R >> >> /Contents 9 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        image("DeviceRGB", "CC4020CC4020CC4020CC40202060D02060D02060D02060D0"),
        stream("", "BT /F 28 Tf 6 22 Td (H) Tj ET 1 g 32 0 32 64 re f 0 g 36 16 12 32 re f q 64 0 0 64 64 0 cm /Photo Do Q"),
        image("DeviceGray", "0000FFFFFFFFFFFF"),
        stream("", "q 128 0 0 64 0 0 cm /Scan Do Q"),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /Band 11 0 R /Ink 12 0 R >> >> /Contents 14 0 R >>".into(),
        image("DeviceRGB", &format!("000000000000{}", "F8ECD4".repeat(6))),
        stream("/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /SMask 13 0 R /BitsPerComponent 8 /Filter /ASCIIHexDecode", &format!("{}>", "00".repeat(64))),
        image("DeviceGray", "FFFFFFFF00000000"),
        stream("", "q 128 0 0 16 0 0 cm /Band Do Q q 128 0 0 16 0 16 cm /Band Do Q q 128 0 0 16 0 32 cm /Band Do Q q 128 0 0 16 0 48 cm /Band Do Q q 32 0 0 32 36 16 cm /Ink Do Q"),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /I 16 0 R >> >> /Contents 17 0 R >>".into(),
        image("DeviceGray", "3030303030303030"),
        stream("", &(0..4).map(|i| {
            let x = 4. + 27.3 * f64::from(i);
            let clip = if plant == Some(SEAMS_BUG) {
                format!("{x:.1} 4 m {:.1} 4 l {:.1} 28 l {:.2} 28 l {x:.1} 28 l h", x + 27.3, x + 27.3, x + 13.65)
            } else {
                format!("{x:.1} 4 27.3 24 re")
            };
            format!("q 27.3 0 0 24 {x:.1} 36 cm /I Do Q q {clip} W n 27.3 0 0 24 {x:.1} 4 cm /I Do Q\n")
        }).collect::<String>()),
        "<< /Type /Page /Parent 2 0 R /Resources << /ExtGState << /A 19 0 R /B 20 0 R >> >> /Contents 21 0 R >>".into(),
        "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 22 0 R >> >>".into(),
        if plant == Some(MASK_BUG) { "<< /Type /ExtGState >>".into() } else { "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 23 0 R >> >>".into() },
        stream("", "q /A gs 1 0 0 rg 4 36 120 20 re f Q q /B gs 1 0 0 rg 4 8 120 20 re f Q"),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 128 64] /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Shading << /S 24 0 R >> >>", "/S sh"),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 128 64] /Group << /S /Transparency >> /Resources << /Shading << /S 24 0 R >> >>", "/S sh"),
        "<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [4 0 124 0] /Extend [true true] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>".into(),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /A 27 0 R /B 28 0 R >> >> /Contents 26 0 R >>".into(),
        stream("", "q 45 0 0 28 4.3 18 cm /A Do Q q 45 0 0 28 68.3 18 cm /B Do Q"),
        picture(if plant == Some(NEAREST_BUG) { "/SMask 29 0 R" } else { "/Interpolate true /SMask 29 0 R" }),
        picture("/Interpolate true /SMask 30 0 R"),
        stream("/Type /XObject /Subtype /Image /Width 32 /Height 20 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode", &ring_and_bars()),
        stream("/Type /XObject /Subtype /Image /Width 32 /Height 20 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Interpolate true", &ring_and_bars()),
        "<< /Type /Page /Parent 2 0 R /Resources << /XObject << /F 33 0 R >> >> /Contents 32 0 R >>".into(),
        stream("", &format!(
            "q 50 0 0 24 12 36 cm /F Do Q q 50 0 0 24 72.25 36.25 cm /F Do Q q 50 0 0 24 12.5 4.5 cm /F Do Q q 50 {} 0 24 72.9 4.9 cm /F Do Q",
            if plant == Some(EDGES_BUG) { "0.0001" } else { "0" }
        )),
        stream("/Type /XObject /Subtype /Image /Width 200 /Height 96 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter [/ASCIIHexDecode /RunLengthDecode]", &frame_image()),
    ])
}

/// `edges`' 200 x 96 white RGB image with a 4-pixel red frame (1.00 pt when drawn at 50 x 24 pt),
/// run-length + hex encoded.
fn frame_image() -> String {
    let mut hex = String::new();
    let literal = |hex: &mut String, bytes: &[u8]| {
        for chunk in bytes.chunks(128) {
            hex.push_str(&format!("{:02x}", chunk.len() - 1));
            for b in chunk {
                hex.push_str(&format!("{b:02x}"));
            }
        }
    };
    let mut border_row = Vec::with_capacity(200 * 3);
    for _ in 0..200 {
        border_row.extend_from_slice(&[255, 0, 0]);
    }
    let mut mid_row = Vec::with_capacity(200 * 3);
    for x in 0..200 {
        if x < 4 || x >= 196 {
            mid_row.extend_from_slice(&[255, 0, 0]);
        } else {
            mid_row.extend_from_slice(&[255, 255, 255]);
        }
    }
    for y in 0..96 {
        literal(&mut hex, if y < 4 || y >= 92 { &border_row } else { &mid_row });
    }
    hex.push_str("80>");
    hex
}

/// A black 32 x 20 image with `extra` in its dictionary.
fn picture(extra: &str) -> String {
    let data = format!("{}>", "00".repeat(32 * 20));
    format!("<< /Type /XObject /Subtype /Image /Width 32 /Height 20 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode {extra} /Length {} >>\nstream\n{data}\nendstream", data.len())
}

/// `pictures`' 32 x 20 soft mask, hex: a ring and four bars 1.4 pixels thick, each pixel its
/// coverage.
fn ring_and_bars() -> String {
    let mut hex = String::new();
    for y in 0..20 {
        for x in 0..32 {
            let mut covered = 0;
            for j in 0..8 {
                for i in 0..8 {
                    let (u, v) = (f64::from(x) + (f64::from(i) + 0.5) / 8., f64::from(y) + (f64::from(j) + 0.5) / 8.);
                    let r = (u - 9.).hypot(v - 10.);
                    if (5.5..7.5).contains(&r) || (u > 19. && u < 30. && v > 2. && v < 17. && (v - 2.) % 4.5 < 1.4) {
                        covered += 1;
                    }
                }
            }
            hex += &format!("{:02x}", (covered * 255 + 32) / 64);
        }
    }
    hex + ">"
}

fn sample(b: &Bitmap, x: u32, y: u32) -> &[u8] {
    let offset = ((y * b.height / 64 * b.width + x * b.width / 128) * 4) as usize;
    &b.data[offset..offset + 3]
}

fn contrast(b: &Bitmap, theme: PageTheme, ink: u32, paper: u32) -> Result<(), String> {
    let (ink, paper) = (sample(b, ink, 32), sample(b, paper, 32));
    let (light, dark) = if theme == PageTheme::Night { (ink, paper) } else { (paper, ink) };
    if light.iter().any(|&c| c < 190) || dark.iter().any(|&c| c > 60) {
        return Err(format!("{theme:?}: ink {ink:?}, paper {paper:?}"));
    }
    Ok(())
}

fn pixels(b: &Bitmap, theme: PageTheme) -> Result<(), String> {
    if b.data.is_empty() || b.truncated || sample(b, 2, 32) != &theme.paper()[..3] {
        return Err(format!("{theme:?}: missing image or wrong page background"));
    }
    contrast(b, theme, 42, 56)?;
    // Look for the glyph's interior without depending on the exact font outline.
    if !(16..48).any(|y| (5..30).any(|x| {
        let c = sample(b, x, y)[0];
        if theme == PageTheme::Night { c > 190 } else { c < 60 }
    })) {
        return Err(format!("{theme:?}: no contrasting text"));
    }
    for (x, expected) in [(80, [204, 64, 32]), (112, [32, 96, 208])] {
        let rgb = sample(b, x, 32);
        if rgb.iter().zip(expected).any(|(&a, b)| a.abs_diff(b) > 4) {
            return Err(format!("{theme:?}: photo at {x} is {rgb:?}, expected {expected:?}"));
        }
    }
    Ok(())
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(Suite)]
}
