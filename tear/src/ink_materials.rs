//! Live ink materials, the way the desktop signing dialog and the CLI produce them: seeded typing
//! and drawing in every handwriting style and material through the shared frame/raster API, CPU
//! output in straight sRGB RGBA within the transparent pad, the same frames on the GPU when
//! READER_TEAR_GPU (or READER_GPU) is set, PNG texture trimming, saving and reloading the app's
//! signature library, and placing the texture on a PDF, saving and reopening it. Plain ink stays
//! ordinary vector outlines/strokes with no image object in the PDF.
//!
//! --plant-bug freezes a live frame at its settled time instead of the requested animation time;
//! the freshness and segment-growth checks must catch it.

use crate::common;
use reader_core::{CancelToken, Document, RenderRequest};
use reader_desktop::app::App;
use reader_desktop::edit::sign::{self as dsign, Create};
use reader_desktop::rune::{Env, Runtime, TextEdit};
use reader_ink::{Drawing, Frame, Material, Style};
use reader_ops::edit::annots;
use reader_ops::edit::sign::{self as engine, Ink, Signature};
use reader_ops::edit::SaveOptions;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Waker};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World};

const HOST: &str = "ink-materials";
const BUG: &str = "ink-materials-settled-only";
const WINDOW: (f32, f32) = (1180.0, 860.0);
const FRAME: f64 = 1.0 / 60.0;
const MAX_STEPS: u32 = 12;
const TEXTS: [&str; 4] = ["Ada", "Ink flow", "Hello", "Mira 42"];
const CORE_TEXTS: [&str; 4] = ["Ada", "Ink, 42!", "Hello, world!", "Léa"];
const COLORS: [[f32; 3]; 4] = [
    [0.78, 0.10, 0.16],
    [0.05, 0.22, 0.78],
    [0.12, 0.52, 0.18],
    [0.62, 0.30, 0.08],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Spec {
    mode: u8,
    material: Option<u8>,
    style: u8,
    ink: u8,
}

impl Spec {
    fn of_create(c: &Create) -> Self {
        Self { mode: c.mode as u8, material: c.material.map(|m| m as u8), style: c.hand as u8, ink: c.ink as u8 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Metrics {
    ink: u32,
    border_clear: bool,
    mean: [f32; 3],
    bbox: [u32; 4],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct CoreReport {
    style: u8,
    material: u8,
    color: u8,
    time: u8,
    w: u32,
    h: u32,
    early: usize,
    segs: usize,
    settled: usize,
    fresh: f32,
    metrics: Metrics,
    gpu: Option<Metrics>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct TrimReport {
    ok: bool,
    w: u32,
    h: u32,
    margin: u32,
    aspect_ok: bool,
    blank_refused: bool,
    color_ok: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct PdfReport {
    has_image: bool,
    ink_pixels: u32,
    bounds_ok: bool,
    hue_ok: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    dialog_open: bool,
    placing: bool,
    saved: Option<Spec>,
    stamp: bool,
    core: Option<CoreReport>,
    trim: Option<TrimReport>,
    pdf: Option<PdfReport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Type { style: u8, material: u8, color: u8, time: u8, size: u8 },
    Draw { material: u8, color: u8, time: u8 },
    Trim,
    Prepare { mode: u8, material: Option<u8>, style: u8, ink: u8, text: u8 },
    Save,
    Reload,
    Place,
    SavePdf,
    New,
}

#[derive(Default, Serialize)]
pub struct Model {
    dialog: bool,
    placing: bool,
    prepared: Option<Spec>,
    saved: Option<Spec>,
    stamp: bool,
}

#[derive(Default)]
struct Saved {
    spec: Option<Spec>,
    stamp: Option<[f64; 4]>,
}

type Rt = Runtime<App>;
type Job = Box<dyn FnOnce(&mut Rt) -> Result<Snap, String> + Send>;

enum Cmd {
    Run(Job, Sender<Result<Snap, String>>),
    Rebuild { open_create: bool, out: Sender<Result<Snap, String>> },
    Close(Sender<()>),
}

pub struct InkMaterialsApp {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
    saved: Arc<Mutex<Saved>>,
    saved_pdf: PathBuf,
    bug: bool,
    gpu: Option<Arc<InkGpu>>,
}

impl InkMaterialsApp {
    fn start(dir: PathBuf, bug: bool, gpu: Option<Arc<InkGpu>>) -> Result<Self, Failure> {
        let pdf_path = dir.join("blank.pdf");
        let body = "1 1 1 rg 0 0 612 792 re f\n";
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{body}endstream", body.len()),
        ];
        std::fs::write(&pdf_path, common::pdf(&objs)).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let owner_dir = dir.clone();
        let owner_pdf = pdf_path.clone();
        let saved = Arc::new(Mutex::new(Saved::default()));
        let owner_saved = Arc::clone(&saved);
        let join = std::thread::Builder::new()
            .name("ink-materials".into())
            .spawn(move || owner(owner_dir, owner_pdf, rx, ready, owner_saved))
            .map_err(|e| Failure::assert("ink-materials/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("ink-materials/start", "app thread stopped"))??;
        Ok(Self {
            tx,
            join: Some(join),
            saved,
            saved_pdf: dir.join("saved.pdf"),
            bug,
            gpu,
        })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Rt) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "app thread gone".to_string())?;
        reply.recv().map_err(|_| "app thread stopped".to_string())?
    }

    fn rebuild(&self, open_create: bool) -> Result<Snap, String> {
        let (out, reply) = channel();
        self.tx.send(Cmd::Rebuild { open_create, out }).map_err(|_| "app thread gone".to_string())?;
        reply.recv().map_err(|_| "app thread stopped".to_string())?
    }

    fn snap(&self) -> Result<Snap, String> {
        let saved = Arc::clone(&self.saved);
        self.run(move |rt| Ok(snap_of(rt, &saved)))
    }
}

impl Drop for InkMaterialsApp {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(Cmd::Close(out));
            let _ = ack.recv();
            let _ = join.join();
        }
    }
}

pub(crate) fn gpu_requested() -> bool {
    let on = |k: &str| {
        std::env::var(k)
            .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "" | "0" | "false" | "off" | "no"))
            .unwrap_or(false)
    };
    on("READER_TEAR_GPU") || on("READER_GPU")
}

fn settle(rt: &mut Rt) {
    rt.invalidate();
    for _ in 0..3 {
        rt.frame(FRAME);
    }
}

fn build(pdf: &Path, open_create: bool) -> Result<Rt, String> {
    let app = reader_desktop::build_headless_app(WINDOW);
    let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
    rt.frame(FRAME);
    rt.state.open_path(pdf.to_path_buf());
    settle(&mut rt);
    let plugin = rt.state.plugins.entries.iter().position(|e|e.package.manifest.id=="handwriting").ok_or("handwriting plugin not installed")?;
    reader_desktop::plugins::enable(&mut rt.state,plugin);
    while rt.state.plugins.entries[plugin].busy() {
        rt.invalidate();
        rt.frame(FRAME);
        std::thread::yield_now();
    }
    if !rt.state.plugins.entries[plugin].enabled {return Err("handwriting plugin activation failed".into());}
    dsign::start(&mut rt.state);
    settle(&mut rt);
    if open_create && rt.state.edit.sg.create.is_none() {
        rt.state.edit.sg.placing = None;
        rt.state.edit.sg.menu_open = true;
        settle(&mut rt);
        rt.try_click("sign-new").map_err(|e| e.to_string())?;
        settle(&mut rt);
    }
    Ok(rt)
}

fn snap_of(rt: &Rt, saved: &Mutex<Saved>) -> Snap {
    let info = saved.lock().unwrap_or_else(|e| e.into_inner());
    Snap {
        dialog_open: rt.state.edit.sg.create.is_some(),
        placing: rt.state.edit.sg.placing.is_some(),
        saved: info.spec,
        stamp: info.stamp.is_some(),
        ..Default::default()
    }
}

fn owner(dir: PathBuf, pdf: PathBuf, rx: Receiver<Cmd>, ready: Sender<Result<(), Failure>>, saved: Arc<Mutex<Saved>>) {
    // SAFETY: tear runs one trial at a time in this host process.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(&pdf, false)));
    let mut rt = match built {
        Ok(Ok(rt)) => rt,
        Ok(Err(e)) => {
            let _ = ready.send(Err(Failure::assert("ink-materials/start", e)));
            return;
        }
        Err(_) => {
            let _ = ready.send(Err(Failure::assert("ink-materials/start", "panic starting app")));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|_| Err("panic in step".into()));
                let _ = out.send(res);
            }
            Cmd::Rebuild { open_create, out } => {
                saved.lock().unwrap_or_else(|e| e.into_inner()).stamp = None;
                drop(rt);
                let rebuilt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(&pdf, open_create)));
                match rebuilt {
                    Ok(Ok(new_rt)) => {
                        rt = new_rt;
                        let _ = out.send(Ok(snap_of(&rt, &saved)));
                    }
                    Ok(Err(e)) => {
                        let _ = out.send(Err(e));
                        return;
                    }
                    Err(_) => {
                        let _ = out.send(Err("panic rebuilding app".into()));
                        return;
                    }
                }
            }
            Cmd::Close(out) => {
                drop(rt);
                let _ = out.send(());
                return;
            }
        }
    }
}

fn prepare(rt: &mut Rt, mode: u8, material: Option<u8>, style: u8, ink: u8, text: u8) -> Result<(), String> {
    let c = rt.state.edit.sg.create.as_mut().ok_or("no create dialog")?;
    c.mode = usize::from(mode);
    c.material = material.map(|i| Material::ALL[usize::from(i)]);
    c.style = material.map(|_| "handwriting".into());
    c.hand = Style::ALL[usize::from(style)];
    c.ink = usize::from(ink);
    c.strokes.clear();
    let words = TEXTS[usize::from(text) % TEXTS.len()];
    rt.state.edit.sg.text = TextEdit::new(words);
    rt.invalidate();
    rt.frame(FRAME);
    rt.try_click(&format!("sign-ink-{ink}")).map_err(|e| e.to_string())?;
    settle(rt);
    if mode == 0 {
        let (cx, cy) = rt.find("sign-pad").ok_or("sign-pad not visible")?;
        let dy = (material.map_or(0.0, f32::from) - 1.5) * 7.0;
        let x0 = cx - 130.0;
        let y0 = cy + dy;
        rt.pointer_move(x0, y0);
        rt.pointer_down(x0, y0);
        rt.frame(FRAME);
        for step in 1u8..=8 {
            let x = x0 + f32::from(step) * 32.0;
            let y = y0 + if step % 2 == 0 { 13.0 } else { -11.0 };
            rt.pointer_move(x, y);
            rt.frame(FRAME);
        }
        rt.pointer_up(x0 + 256.0, y0);
        settle(rt);
    }
    Ok(())
}

fn save(rt: &mut Rt, saved: &Mutex<Saved>) -> Result<(), String> {
    let spec = rt.state.edit.sg.create.as_ref().map(Spec::of_create).ok_or("no create dialog")?;
    rt.try_click("sign-save").map_err(|e| e.to_string())?;
    settle(rt);
    if rt.state.edit.sg.create.is_some() {
        return Err("signature was not stored".into());
    }
    if rt.state.edit.sg.placing.is_none() {
        return Err("stored signature is not ready to place".into());
    }
    saved.lock().unwrap_or_else(|e| e.into_inner()).spec = Some(spec);
    Ok(())
}

fn place(rt: &mut Rt, saved: &Mutex<Saved>) -> Result<(), String> {
    let (px, py) = rt.find("page-0").ok_or("page-0 not visible")?;
    rt.pointer_move(px, py);
    rt.pointer_down(px, py);
    rt.frame(FRAME);
    rt.pointer_up(px, py);
    settle(rt);
    if rt.state.edit.sg.placing.is_some() {
        return Err("signature was not placed".into());
    }
    let ed = rt.state.tab().and_then(|t| t.edit.editor.as_ref()).ok_or("no editor after placement")?;
    let list = annots::list(&ed.doc, 0).map_err(|e| e.to_string())?;
    let stamp = list.into_iter().rev().find(|a| a.subtype == "Stamp").ok_or("no stamp on page")?;
    saved.lock().unwrap_or_else(|e| e.into_inner()).stamp = Some(stamp.rect);
    Ok(())
}

fn save_pdf(rt: &mut Rt, path: &Path, saved: &Mutex<Saved>) -> Result<PdfReport, String> {
    let ed = rt.state.tab().and_then(|t| t.edit.editor.as_ref()).ok_or("no editor")?;
    let bytes = ed.doc.to_bytes(&SaveOptions::default()).map_err(|e| e.to_string())?;
    std::fs::write(path, &bytes).map_err(|e| e.to_string())?;
    let reopened = std::fs::read(path).map_err(|e| e.to_string())?;
    let doc = Document::from_bytes(reopened.clone(), None).map_err(|e| e.to_string())?;
    let bm = doc.render(&RenderRequest::page(0, 1.5), &CancelToken::new()).map_err(|e| e.to_string())?;
    let (info_spec, rect) = {
        let info = saved.lock().unwrap_or_else(|e| e.into_inner());
        (info.spec.ok_or("no saved signature")?, info.stamp.ok_or("no placed stamp")?)
    };
    if info_spec.mode > 1 || usize::from(info_spec.style) >= Style::ALL.len() {
        return Err("saved signature has an invalid mode or style".into());
    }
    let has = |needle: &[u8]| reopened.windows(needle.len()).any(|w| w == needle);
    let has_image = has(b"/Subtype/Image") || has(b"/Subtype /Image");
    let scale = 1.5f64;
    let (rx0, rx1) = (rect[0] * scale, rect[2] * scale);
    let (ry0, ry1) = (rect[1] * scale, rect[3] * scale);
    let (w, h) = (bm.width as usize, bm.height as usize);
    let mut ink_pixels = 0u32;
    let (mut x0, mut y0, mut x1, mut y1) = (w as u32, h as u32, 0u32, 0u32);
    let mut best_blue = (i32::MIN, [0u8; 3]);
    let mut darkest = (u32::MAX, [0u8; 3]);
    for (i, px) in bm.data.as_chunks::<4>().0.iter().enumerate() {
        if px[0] > 244 && px[1] > 244 && px[2] > 244 {
            continue;
        }
        ink_pixels += 1;
        let (x, y) = ((i % w) as u32, (i / w) as u32);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        let blue = i32::from(px[2]) - i32::from(px[0]);
        if blue > best_blue.0 {
            best_blue = (blue, [px[0], px[1], px[2]]);
        }
        let luma = u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]);
        if luma < darkest.0 {
            darkest = (luma, [px[0], px[1], px[2]]);
        }
    }
    let tol = 4.0f64;
    let inside = f64::from(x0) >= rx0 - tol
        && f64::from(y0) >= ry0 - tol
        && f64::from(x1) <= rx1 + tol
        && f64::from(y1) <= ry1 + tol;
    let bounds_ok = ink_pixels > 0 && inside && x1 > x0 && y1 > y0;
    let hue_ok = if info_spec.ink == 1 {
        let [r, g, b] = best_blue.1;
        best_blue.0 >= 50 && b >= 110 && r <= 190 && i32::from(b) - i32::from(r) >= 50 && b >= g
    } else {
        let [r, g, b] = darkest.1;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        mx - mn <= 45 && u32::from(r) + u32::from(g) + u32::from(b) <= 3 * 170
    };
    Ok(PdfReport { has_image, ink_pixels, bounds_ok, hue_ok })
}

fn trim_report() -> Result<TrimReport, String> {
    let (w, h) = (120usize, 60usize);
    let mut rgba = vec![0u8; w * h * 4];
    let (bx0, bx1, by0, by1) = (30usize, 54usize, 18usize, 28usize);
    for y in by0..by1 {
        for x in bx0..bx1 {
            let o = (y * w + x) * 4;
            rgba[o..o + 4].copy_from_slice(&[200, 40, 60, 255]);
        }
    }
    let sig: Signature = engine::texture(w as u32, h as u32, &rgba).map_err(|e| e.to_string())?;
    let Ink::Image { png } = &sig.ink else {
        return Err("texture didn't store an image".into());
    };
    if png.len() < 24 {
        return Err("texture PNG is truncated".into());
    }
    let pw = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let ph = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    let ink_w = (bx1 - bx0) as u32;
    let ink_h = (by1 - by0) as u32;
    let margin_x = pw.saturating_sub(ink_w) / 2;
    let margin_y = ph.saturating_sub(ink_h) / 2;
    let ok = pw > ink_w && ph > ink_h && pw <= ink_w + 24 && ph <= ink_h + 24 && margin_x == margin_y;
    let aspect = sig.size[0] / sig.size[1].max(1e-6);
    let aspect_ok = (aspect - pw as f32 / ph.max(1) as f32).abs() < 0.03;
    let blank = vec![0u8; w * h * 4];
    let blank_refused = engine::texture(w as u32, h as u32, &blank).is_err();
    let rendered = engine::render(&sig, 60).map_err(|e| e.to_string())?;
    let color_ok = rendered.2.as_chunks::<4>().0.iter().any(|px| {
        px[0] > 120 && i32::from(px[0]) - i32::from(px[1]) > 60 && i32::from(px[0]) - i32::from(px[2]) > 40
    });
    Ok(TrimReport { ok, w: pw, h: ph, margin: margin_x, aspect_ok, blank_refused, color_ok })
}

fn hue_ok(color: u8, mean: [f32; 3]) -> bool {
    let [r, g, b] = mean;
    let eps = 0.012f32;
    match color {
        0 => r > g + eps && r > b + eps,
        1 => b > r + eps && b > g + eps,
        2 => g > r + eps && g > b + eps,
        _ => r > g + eps && g > b + eps,
    }
}

fn metrics_of(rgba: &[u8], w: u32, h: u32) -> Result<Metrics, String> {
    let (wu, hu) = (w as usize, h as usize);
    if rgba.len() != wu * hu * 4 {
        return Err("RGBA buffer has the wrong length".into());
    }
    let mut ink = 0u32;
    let mut border_clear = true;
    let mut sum = [0f64; 3];
    let mut weight = 0f64;
    let mut bbox = [w, h, 0, 0];
    for y in 0..hu {
        for x in 0..wu {
            let o = (y * wu + x) * 4;
            let px = &rgba[o..o + 4];
            let a = px[3];
            if a > 0 {
                ink += 1;
                let wt = f64::from(a);
                for c in 0..3 {
                    sum[c] += f64::from(px[c]) * wt;
                }
                weight += wt;
                let (xu, yu) = (x as u32, y as u32);
                bbox[0] = bbox[0].min(xu);
                bbox[1] = bbox[1].min(yu);
                bbox[2] = bbox[2].max(xu + 1);
                bbox[3] = bbox[3].max(yu + 1);
            }
            if (x == 0 || y == 0 || x + 1 == wu || y + 1 == hu) && a > 0 {
                border_clear = false;
            }
        }
    }
    let mean = if weight > 0.0 { [0, 1, 2].map(|c| (sum[c] / weight) as f32) } else { [0.0; 3] };
    Ok(Metrics { ink, border_clear, mean, bbox })
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: reader_ink_gpu::Renderer,
}

pub(crate) fn poll_once<F: Future>(future: F) -> Option<F::Output> {
    let mut future = std::pin::pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

impl Gpu {
    fn new() -> Result<Self, String> {
        reader_desktop::rune::gpu::register_wgsl_compiler();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = poll_once(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok_or("GPU adapter request didn't finish")?
            .map_err(|e| format!("no GPU adapter: {e}"))?;
        let desc = wgpu::DeviceDescriptor { label: Some("ink materials test"), ..Default::default() };
        let (device, queue) = poll_once(adapter.request_device(&desc))
            .ok_or("GPU device request didn't finish")?
            .map_err(|e| format!("no GPU device: {e}"))?;
        let renderer = reader_ink_gpu::Renderer::new(&device);
        Ok(Self { device, queue, renderer })
    }

    fn render(&mut self, frame: &Frame, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let Self { device, queue, renderer } = self;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ink materials") });
        let texture = renderer.render(device, queue, &mut encoder, frame, width, height);
        queue.submit([encoder.finish()]);
        let (tx, rx) = channel();
        reader_ink_gpu::readback::capture(device, queue, texture, move |pixels| {
            let _ = tx.send(pixels);
        });
        rx.recv().map_err(|_| "GPU readback stopped".to_string())?.ok_or_else(|| "GPU readback returned no pixels".into())
    }
}

enum GpuMsg {
    Render(Frame, u32, u32, Sender<Result<Vec<u8>, String>>),
    Stop,
}

struct InkGpu {
    tx: Sender<GpuMsg>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl InkGpu {
    fn start() -> Result<Self, String> {
        let (tx, rx) = channel();
        let (ready, ack) = channel();
        let join = std::thread::Builder::new()
            .name("ink-materials-gpu".into())
            .spawn(move || {
                let mut gpu = match Gpu::new() {
                    Ok(g) => g,
                    Err(e) => {
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                if ready.send(Ok(())).is_err() {
                    return;
                }
                while let Ok(msg) = rx.recv() {
                    match msg {
                        GpuMsg::Render(frame, w, h, out) => {
                            let _ = out.send(gpu.render(&frame, w, h));
                        }
                        GpuMsg::Stop => return,
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match ack.recv() {
            Ok(Ok(())) => Ok(Self { tx, join: Some(join) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("GPU worker stopped".into()),
        }
    }

    fn render(&self, frame: &Frame, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let (out, reply) = channel();
        self.tx.send(GpuMsg::Render(frame.clone(), width, height, out)).map_err(|_| "GPU worker gone".to_string())?;
        reply.recv().map_err(|_| "GPU worker stopped".to_string())?
    }
}

impl Drop for InkGpu {
    fn drop(&mut self) {
        let _ = self.tx.send(GpuMsg::Stop);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl InkMaterialsApp {
    #[allow(clippy::too_many_arguments)]
    fn core_report(&mut self, drawing: &Drawing, material: Material, color: [f32; 3], time: u8, size: u8, style: u8, material_idx: u8, color_idx: u8) -> Result<CoreReport, String> {
        let (w, h) = match size {
            0 => (448u32, 160u32),
            1 => (896u32, 320u32),
            _ => (1792u32, 640u32),
        };
        let settled_at = drawing.duration + reader_ink::SETTLE;
        let at = match time {
            0 => 0.0,
            1 => drawing.duration * 0.5,
            _ => settled_at,
        };
        let early = drawing.frame(material, color, 0.0).segments.len();
        let settled = drawing.frame(material, color, settled_at).segments.len();
        let used_time = if self.bug { settled_at } else { at };
        let frame = drawing.frame(material, color, used_time);
        // The same absolute time reached after a seek must land on exactly
        // the same drops, even when the user changed pigment in between.
        let other = drawing.frame(material, COLORS[(usize::from(color_idx) + 1) % COLORS.len()], used_time);
        if frame.seed != other.seed || frame.segments.len() != other.segments.len()
            || frame.segments.iter().zip(&other.segments).any(|(a, b)| a.a != b.a || a.b != b.b)
        {
            return Err("recolouring moved the ink".into());
        }
        for end in frame.segments.iter().flat_map(|s| [s.a, s.b]) {
            if !end.iter().all(|v| v.is_finite()) || end[2] < 0.0 || !(0.0..=1.0).contains(&end[3]) {
                return Err(format!("invalid brush sample {end:?}"));
            }
        }
        let segs = frame.segments.len();
        let fresh = frame.segments.iter().map(|s| s.a[3].max(s.b[3])).fold(0.0f32, f32::max);
        let rgba = reader_ink::raster(&frame, w, h);
        let metrics = metrics_of(&rgba, w, h)?;
        let gpu = if let Some(renderer) = &self.gpu {
            let pixels = renderer.render(&frame, w, h)?;
            Some(metrics_of(&pixels, w, h)?)
        } else {
            None
        };
        Ok(CoreReport { style, material: material_idx, color: color_idx, time, w, h, early, segs, settled, fresh, metrics, gpu })
    }
}

// Recreating a Vulkan device for every trial exhausted the driver after
// 26 runs on Linux. Keep one worker for the suite; each render clears both
// targets, and each trial still gets its own app, PDF and signature library.
type Worker = Arc<OnceLock<Result<Arc<InkGpu>, String>>>;
pub struct InkMaterialsHost(Worker);

impl Host for InkMaterialsHost {
    type App = InkMaterialsApp;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<InkMaterialsApp, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let gpu = if gpu_requested() {
            Some(self.0.get_or_init(|| InkGpu::start().map(Arc::new)).clone().map_err(|e| Failure::assert(HOST, e))?)
        } else {
            None
        };
        InkMaterialsApp::start(dir, ctx.bug.as_deref() == Some(BUG), gpu)
    }

    fn act(&self, app: &mut InkMaterialsApp, action: Action, _ctx: &HostCtx) -> Result<Snap, Failure> {
        let saved = Arc::clone(&app.saved);
        let out_pdf = app.saved_pdf.clone();
        match action {
            Action::Type { style, material, color, time, size } => {
                let st = Style::ALL[usize::from(style) % Style::ALL.len()];
                let mat = Material::ALL[usize::from(material) % Material::ALL.len()];
                let text = CORE_TEXTS[(usize::from(style) + usize::from(material)) % CORE_TEXTS.len()];
                let drawing = reader_ink::typed(text, st);
                let col = COLORS[usize::from(color) % COLORS.len()];
                let report = app.core_report(&drawing, mat, col, time, size, style, material, color).map_err(|e| Failure::assert(HOST, e))?;
                Ok(Snap { core: Some(report), ..Default::default() })
            }
            Action::Draw { material, color, time } => {
                let mat = Material::ALL[usize::from(material) % Material::ALL.len()];
                let strokes = [vec![[70.0, 92.0], [120.0, 76.0], [170.0, 105.0], [225.0, 78.0], [285.0, 96.0], [340.0, 84.0]]];
                let drawing = reader_ink::drawn(&strokes);
                let col = COLORS[usize::from(color) % COLORS.len()];
                let report = app.core_report(&drawing, mat, col, time, 0, 0, material, color).map_err(|e| Failure::assert(HOST, e))?;
                Ok(Snap { core: Some(report), ..Default::default() })
            }
            Action::Trim => {
                let report = trim_report().map_err(|e| Failure::assert(HOST, e))?;
                Ok(Snap { trim: Some(report), ..Default::default() })
            }
            Action::Prepare { mode, material, style, ink, text } => app
                .run(move |rt| {
                    prepare(rt, mode, material, style, ink, text)?;
                    Ok(snap_of(rt, &saved))
                })
                .map_err(|e| Failure::assert(HOST, e)),
            Action::Save => app
                .run(move |rt| {
                    save(rt, &saved)?;
                    Ok(snap_of(rt, &saved))
                })
                .map_err(|e| Failure::assert(HOST, e)),
            Action::Reload => app.rebuild(false).map_err(|e| Failure::assert(HOST, e)),
            Action::Place => app
                .run(move |rt| {
                    place(rt, &saved)?;
                    Ok(snap_of(rt, &saved))
                })
                .map_err(|e| Failure::assert(HOST, e)),
            Action::SavePdf => {
                let report = app
                    .run(move |rt| {
                        let report = save_pdf(rt, &out_pdf, &saved)?;
                        Ok(Snap { pdf: Some(report), ..Default::default() })
                    })
                    .map_err(|e| Failure::assert(HOST, e))?;
                Ok(report)
            }
            Action::New => app.rebuild(true).map_err(|e| Failure::assert(HOST, e)),
        }
    }

    fn observe(&self, app: &InkMaterialsApp, _ctx: &HostCtx) -> Option<Snap> {
        app.snap().ok()
    }
}

fn check_metrics(m: &Metrics, color: u8, w: u32, h: u32) -> Result<(), Failure> {
    if m.ink == 0 {
        return Err(Failure::assert("raster-empty", "expected ink pixels"));
    }
    if m.ink >= w * h {
        return Err(Failure::assert("raster-transparent", format!("expected transparent background, got {} of {} pixels", m.ink, w * h)));
    }
    if !m.border_clear {
        return Err(Failure::assert("raster-bounds", "ink reached the pad border"));
    }
    if m.bbox[0] >= m.bbox[2] || m.bbox[1] >= m.bbox[3] || m.bbox[2] > w || m.bbox[3] > h {
        return Err(Failure::assert("raster-bbox", format!("invalid ink bounds {:?}", m.bbox)));
    }
    if !hue_ok(color, m.mean) {
        return Err(Failure::assert("raster-color", format!("selected hue {color} not preserved in mean {:?}", m.mean)));
    }
    Ok(())
}

fn check_core(r: &CoreReport) -> Result<(), Failure> {
    if r.settled < r.early || r.segs > r.settled {
        return Err(Failure::assert("ink-segments", format!("segments early {} frame {} settled {}", r.early, r.segs, r.settled)));
    }
    match r.time {
        0 => {
            if r.segs != r.early || r.segs >= r.settled || r.fresh <= 0.0 {
                return Err(Failure::assert("ink-live-start", format!("segments {} early {} settled {} fresh {}", r.segs, r.early, r.settled, r.fresh)));
            }
        }
        1 => {
            if r.segs <= r.early || r.segs >= r.settled || r.fresh <= 0.0 {
                return Err(Failure::assert("ink-live-mid", format!("segments {} early {} settled {} fresh {}", r.segs, r.early, r.settled, r.fresh)));
            }
        }
        _ => {
            if r.segs != r.settled || r.fresh.abs() > 1e-5 {
                return Err(Failure::assert("ink-settled", format!("segments {} settled {} fresh {}", r.segs, r.settled, r.fresh)));
            }
        }
    }
    check_metrics(&r.metrics, r.color, r.w, r.h)?;
    if let Some(g) = &r.gpu {
        check_metrics(g, r.color, r.w, r.h).map_err(|f| {
            let name = format!("gpu-{}", f.name.unwrap_or_default());
            Failure::assert(name, format!("GPU style {} material {} time {}: {}", r.style, r.material, r.time, f.message))
        })?;
        let center = |m: &Metrics| {
            (
                (f64::from(m.bbox[0]) + f64::from(m.bbox[2])) * 0.5,
                (f64::from(m.bbox[1]) + f64::from(m.bbox[3])) * 0.5,
            )
        };
        let (cx, cy) = center(&r.metrics);
        let (gx, gy) = center(g);
        let limit = 0.08 * f64::from(r.w.max(r.h));
        if (cx - gx).hypot(cy - gy) > limit {
            return Err(Failure::assert("gpu-bounds-match", format!("GPU bbox {:?} doesn't match CPU bbox {:?}", g.bbox, r.metrics.bbox)));
        }
        let (ax0, ay0, ax1, ay1) = (r.metrics.bbox[0].max(g.bbox[0]), r.metrics.bbox[1].max(g.bbox[1]), r.metrics.bbox[2].min(g.bbox[2]), r.metrics.bbox[3].min(g.bbox[3]));
        if ax1 <= ax0 || ay1 <= ay0 {
            return Err(Failure::assert("gpu-overlap", format!("GPU bbox {:?} doesn't overlap CPU bbox {:?}", g.bbox, r.metrics.bbox)));
        }
    }
    Ok(())
}

fn check_trim(r: &TrimReport) -> Result<(), Failure> {
    if !r.ok || r.margin == 0 || r.margin > 12 {
        return Err(Failure::assert("texture-trim", format!("unexpected crop {}x{} margin {}", r.w, r.h, r.margin)));
    }
    if !r.aspect_ok {
        return Err(Failure::assert("texture-aspect", format!("cropped size doesn't match PNG {}x{}", r.w, r.h)));
    }
    if !r.blank_refused {
        return Err(Failure::assert("texture-blank", "blank RGBA must be refused"));
    }
    if !r.color_ok {
        return Err(Failure::assert("texture-color", "trimmed PNG lost its ink colour"));
    }
    Ok(())
}

#[derive(Default)]
pub struct InkMaterials(Worker);

impl Test for InkMaterials {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Live ink materials: every handwriting style and material, CPU/GPU RGBA bounds and colour, PNG texture trim, library save/reload and PDF save/reopen, with plain vector ink preserved".into()),
            max_steps: Some(MAX_STEPS),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, InkMaterialsHost(self.0.clone()))
    }

    fn state(&self) -> Model {
        Model { dialog: true, placing: false, prepared: None, saved: None, stamp: false }
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let mut out = Vec::new();
        for style in 0..5u8 {
            for material in 0..4u8 {
                let color = (style + material) % 4;
                let time = (style + material * 2) % 3;
                let size = if style == 4 && material == 1 { 2 } else { 1 };
                out.push(Choice::exact(Action::Type { style, material, color, time, size }).weight(1));
            }
        }
        for material in 0..4u8 {
            out.push(Choice::exact(Action::Draw { material, color: (material + 1) % 4, time: 1 }).weight(1));
        }
        out.push(Choice::exact(Action::Trim).weight(1));
        let st: &Model = &*w.state;
        if st.dialog && st.prepared.is_none() {
            for mode in 0..2u8 {
                for mi in 0..5u8 {
                    let m = if mi == 4 { None } else { Some(mi) };
                    let k = (w.step as u8).wrapping_add(mode).wrapping_add(mi);
                    let style = k % 5;
                    let ink = (k + mi) % 2;
                    let text = ((usize::from(k) + usize::from(mi)) % TEXTS.len()) as u8;
                    out.push(Choice::exact(Action::Prepare { mode, material: m, style, ink, text }).weight(2));
                }
            }
        }
        if st.dialog && st.prepared.is_some() {
            out.push(Choice::exact(Action::Save).weight(24));
        }
        if st.placing {
            out.push(Choice::exact(Action::Place).weight(14));
            out.push(Choice::exact(Action::Reload).weight(3));
        }
        if st.stamp {
            out.push(Choice::exact(Action::SavePdf).weight(14));
            out.push(Choice::exact(Action::New).weight(2));
            out.push(Choice::exact(Action::Reload).weight(2));
        }
        out
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        match &action {
            Action::Prepare { mode, material, style, ink, .. } => {
                w.state.prepared = Some(Spec { mode: *mode, material: *material, style: *style, ink: *ink });
            }
            Action::Save => {
                let p = w.state.prepared.take().ok_or_else(|| Failure::assert("save-state", "no prepared signature"))?;
                w.state.saved = Some(p);
                w.state.dialog = false;
                w.state.placing = true;
                w.state.stamp = false;
            }
            Action::Place => {
                w.state.placing = false;
                w.state.stamp = true;
            }
            Action::Reload => {
                let has = w.state.saved.is_some();
                w.state.dialog = !has;
                w.state.placing = has;
                w.state.prepared = None;
                w.state.stamp = false;
            }
            Action::New => {
                w.state.dialog = true;
                w.state.placing = false;
                w.state.prepared = None;
                w.state.stamp = false;
            }
            _ => {}
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, Model>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let snap: Snap = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        match sent.decode::<Action>()? {
            Action::Type { .. } | Action::Draw { .. } => {
                let r = snap.core.ok_or_else(|| Failure::assert("core-report", "missing core render report"))?;
                check_core(&r)?;
            }
            Action::Trim => {
                let r = snap.trim.ok_or_else(|| Failure::assert("trim-report", "missing trim report"))?;
                check_trim(&r)?;
            }
            Action::SavePdf => {
                let r = snap.pdf.ok_or_else(|| Failure::assert("pdf-report", "missing PDF report"))?;
                let spec = w.state.saved.ok_or_else(|| Failure::assert("pdf-saved", "no saved signature"))?;
                if r.has_image != spec.material.is_some() {
                    return Err(Failure::assert("pdf-image-mode", format!("material {:?} has_image={}", spec.material, r.has_image)));
                }
                if !r.bounds_ok || r.ink_pixels == 0 {
                    return Err(Failure::assert("pdf-bounds", format!("placed signature ink outside its stamp or empty ({} pixels)", r.ink_pixels)));
                }
                if !r.hue_ok {
                    return Err(Failure::assert("pdf-color", format!("placed signature colour lost for ink {}", spec.ink)));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let snap: Snap = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or_default()).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        let st: &Model = &*w.state;
        if snap.dialog_open != st.dialog {
            return Err(Failure::assert("dialog-open", format!("expected {}, got {}", st.dialog, snap.dialog_open)));
        }
        if snap.placing != st.placing {
            return Err(Failure::assert("placing", format!("expected {}, got {}", st.placing, snap.placing)));
        }
        if snap.saved != st.saved {
            return Err(Failure::assert("saved", format!("expected {:?}, got {:?}", st.saved, snap.saved)));
        }
        if snap.stamp != st.stamp {
            return Err(Failure::assert("stamp", format!("expected {}, got {}", st.stamp, snap.stamp)));
        }
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(InkMaterials::default())]
}
