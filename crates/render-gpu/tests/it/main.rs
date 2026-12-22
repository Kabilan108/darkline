use reader_core::display::{
    ListOptions,
    vello_cpu::{
        kurbo::{Affine, Rect},
        peniko::Color,
    },
};
use reader_core::{Document, PageTheme};
use reader_render_gpu::{Clip, Gpu, PageScene, Placement, Presenter, Renderer, TARGET_FORMAT, target_texture, wgpu};
use rune_core::task::block_on;

fn pixels(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 64 * 64 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None },
        },
        texture.size(),
    );
    gpu.queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    slice.get_mapped_range().unwrap().to_vec()
}

/// PDF with coloured artwork plus a top-level Screen-blended highlight over text-like bars,
/// so the test checks both split-pane clipping and Screen highlight isolation over paper.
fn test_pdf() -> Document {
    // Keep page corner (12, 12) in top-down space (PDF y=52) clear paper, put red art in the
    // middle and a top-level Screen-blended highlight across PDF y=26..38 (top-down y=26..38).
    let stream = b"1 0 0 rg 16 16 24 10 re f\n\
                   0.1 0.1 0.1 rg 16 28 32 8 re f\n\
                   /GS1 gs 0.9 0.8 0.1 rg 16 26 32 12 re f\n";
    let pdf = format!(
        "%PDF-1.4\n\
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
2 0 obj << /Type /Pages /Count 1 /Kids [3 0 R] >> endobj\n\
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 64 64] /Resources << /ExtGState << /GS1 << /Type /ExtGState /BM /Screen /ca 0.5 >> >> >> /Contents 4 0 R >> endobj\n\
4 0 obj << /Length {} >> stream\n{}endstream\nendobj\n\
trailer << /Root 1 0 R /Size 5 >>\n\
%%EOF",
        stream.len(),
        std::str::from_utf8(stream).unwrap(),
    );
    Document::from_bytes(pdf.into_bytes(), None).unwrap()
}

/// Clamp a page quad to the same rounded integer clip partition as `PageCompositor`, and composite
/// every slot through `Presenter` into an offscreen render-pass target over a bright magenta clear
/// colour so any cross-pane bleed or fractional seam leak fails immediately.
fn present_all(
    gpu: &Gpu,
    presenter: &mut Presenter,
    src_view: &wgpu::TextureView,
    dst: &wgpu::Texture,
    dst_view: &wgpu::TextureView,
    slots: &[([f32; 4], [f32; 4])],
) -> Vec<u8> {
    let rects: Vec<([f32; 4], Clip)> = slots
        .iter()
        .map(|&(r, c)| {
            let clip_px = c.map(f32::round);
            let x0 = r[0].max(clip_px[0]);
            let y0 = r[1].max(clip_px[1]);
            let x1 = (r[0] + r[2]).min(clip_px[2]).max(x0);
            let y1 = (r[1] + r[3]).min(clip_px[3]).max(y0);
            ([x0, y0, x1, y1], Clip { rect: clip_px, radii: [0.0; 4] })
        })
        .collect();
    presenter.prepare(&gpu.device, &gpu.queue, src_view, &rects, (64, 64), [0.0, 0.0], false);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("present-split-test"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (i, &(_, c)) in slots.iter().enumerate() {
            // Simulate Rune's slot_scissor (floor/ceil expansion on fractional clips).
            let sx = c[0].floor().clamp(0.0, 64.0) as u32;
            let sy = c[1].floor().clamp(0.0, 64.0) as u32;
            let sx1 = c[2].ceil().clamp(0.0, 64.0) as u32;
            let sy1 = c[3].ceil().clamp(0.0, 64.0) as u32;
            if sx1 > sx && sy1 > sy {
                pass.set_scissor_rect(sx, sy, sx1 - sx, sy1 - sy);
                presenter.draw(&gpu.device, &mut pass, TARGET_FORMAT, i);
            }
        }
    }
    gpu.queue.submit([enc.finish()]);
    pixels(gpu, dst)
}

#[test]
fn split_pages_share_a_target_without_painting_each_other() {
    if std::env::var_os("READER_TEST_GPU").is_none() {
        return;
    }
    rune_render_core::register_wgsl_compiler();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu { device, queue, adapter: adapter.get_info().name };
    let mut renderer = Renderer::new(&gpu.device).unwrap();
    let mut presenter = Presenter::new(&gpu.device);
    let target = target_texture(&gpu.device, 64, 64);
    let view = target.create_view(&Default::default());
    let composite = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("composite-dst"),
        size: wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let composite_view = composite.create_view(&Default::default());

    let doc = test_pdf();
    let page = |theme| PageScene::build_with(&doc, 0, 1.0, ListOptions { theme, ..Default::default() }).unwrap();
    let light = page(PageTheme::Original);
    let night = page(PageTheme::Night);
    let mut draw = |pages: &[Placement<'_>]| {
        renderer.render_complete(&gpu, &view, 64, 64, Color::TRANSPARENT, pages).unwrap();
        pixels(&gpu, &target)
    };

    // Zoomed 2x page covering the entire 64x64 target in both panes.
    let transform = Affine::translate((-24.0, -24.0)) * Affine::scale(2.0);
    let page_rect = [-24.0f32, -24.0, 128.0, 128.0];
    let left_base = Placement { scene: &light, transform, clip: None };
    let right_base = Placement { scene: &night, transform, clip: None };
    let a = draw(&[left_base]);
    let b = draw(&[right_base]);
    assert_eq!(a[..4], PageTheme::Original.paper());
    assert_eq!(b[..4], PageTheme::Night.paper());
    // Artwork pixels must differ from bare paper so clipping is tested over real content.
    assert_ne!(a[..4], a[4 * (32 * 64 + 32)..4 * (32 * 64 + 32) + 4]);

    // Side-by-side and stacked splits across integer and fractional divider edges, both draw orders,
    // verifying BOTH the shared target texture AND the final Presenter composite pass.
    for stacked in [false, true] {
        for edge in [32.0, 31.25, 31.5, 31.75] {
            let (first, second) = if stacked {
                (Rect::new(0.0, 0.0, 64.0, edge), Rect::new(0.0, edge, 64.0, 64.0))
            } else {
                (Rect::new(0.0, 0.0, edge, 64.0), Rect::new(edge, 0.0, 64.0, 64.0))
            };
            let first_arr = [first.x0 as f32, first.y0 as f32, first.x1 as f32, first.y1 as f32];
            let second_arr = [second.x0 as f32, second.y0 as f32, second.x1 as f32, second.y1 as f32];
            let left = Placement { clip: Some(first), ..left_base };
            let right = Placement { clip: Some(second), ..right_base };
            for (pages, slots) in [
                ([right, left], [(page_rect, second_arr), (page_rect, first_arr)]),
                ([left, right], [(page_rect, first_arr), (page_rect, second_arr)]),
            ] {
                let result = draw(&pages);
                let presented = present_all(&gpu, &mut presenter, &view, &composite, &composite_view, &slots);
                for (stage, img) in [("target", &result), ("presented", &presented)] {
                    let wrong = img
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .enumerate()
                        .filter(|(i, pixel)| {
                            let pos = if stacked { i / 64 } else { i % 64 };
                            let expected = if pos < edge.round() as usize { &a } else { &b };
                            pixel.as_slice() != &expected[i * 4..i * 4 + 4]
                        })
                        .count();
                    assert_eq!(wrong, 0, "stage={stage} stacked={stacked} edge={edge}");
                }
            }
        }
    }

    // 90-degree rotation at fractional coordinates must not double anti-alias its outer edge,
    // both unclipped and with a containing viewport clip (cos(PI/2) is ~6e-17, not exact 0.0).
    let rot90 = Affine::translate((42.5, 10.5)) * Affine::rotate(std::f64::consts::FRAC_PI_2) * Affine::scale(0.5);
    for clip in [None, Some(Rect::new(0.0, 0.0, 64.0, 64.0))] {
        let rot90_img = draw(&[Placement { scene: &light, transform: rot90, clip }]);
        let edge_alpha = rot90_img[4 * (20 * 64 + 10) + 3];
        assert!((115..=140).contains(&edge_alpha), "clip={clip:?}: expected single-pass ~50% AA alpha, got {edge_alpha}");
    }

    // Oblique rotated placement must stay strictly inside its clip rect.
    let rotated = Placement {
        scene: &night,
        transform: Affine::translate((32.0, 32.0)) * Affine::rotate(0.4) * Affine::translate((-32.0, -32.0)),
        clip: Some(Rect::new(32.0, 0.0, 64.0, 64.0)),
    };
    let rot_out = draw(&[rotated]);
    let leaked_left = rot_out
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, pixel)| (i % 64) < 32 && **pixel != [0, 0, 0, 0])
        .count();
    assert_eq!(leaked_left, 0, "rotated placement bled into clipped-out half");
    let painted_right = rot_out
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, pixel)| (i % 64) >= 32 && **pixel != [0, 0, 0, 0])
        .count();
    assert!(painted_right > 0, "rotated placement should paint inside its clip");

    // Empty, inverted, off-screen, and NaN clips must be skipped without painting a pixel.
    for clip in [
        Rect::new(1.0, 0.0, 1.0, 64.0),
        Rect::new(12.0, 0.0, 5.0, 64.0),
        Rect::new(-20.0, -20.0, -1.0, -1.0),
        Rect::new(64.0, 0.0, 128.0, 64.0),
        Rect::new(f64::NAN, 0.0, 64.0, 64.0),
    ] {
        let hidden = Placement { clip: Some(clip), ..right_base };
        assert_eq!(draw(&[left_base, hidden]), a);
        assert!(draw(&[hidden]).iter().all(|&v| v == 0));
    }
}

/// A 64 x 64 page drawing `content` with `resources`; `extra` are objects 5 on.
fn page_pdf(resources: &str, content: &str, extra: &[&str]) -> Document {
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 64 64] /Resources << {resources} >> /Contents 4 0 R >>"),
        format!("<< /Length {} >> stream\n{content}\nendstream", content.len()),
    ];
    objs.extend(extra.iter().map(|o| o.to_string()));
    let mut pdf = String::from("%PDF-1.7\n");
    for (i, o) in objs.iter().enumerate() {
        pdf += &format!("{} 0 obj {o} endobj\n", i + 1);
    }
    pdf += &format!("trailer << /Root 1 0 R /Size {} >>\n%%EOF", objs.len() + 1);
    Document::from_bytes(pdf.into_bytes(), None).unwrap()
}

/// A form XObject the size of the page, a transparency group with these `/I` and `/K`.
fn group(isolated: bool, knockout: bool, resources: &str, content: &str) -> String {
    format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 64 64] /Resources << {resources} >> /Group << /S /Transparency /I {isolated} /K {knockout} >> /Length {} >> stream\n{content}\nendstream",
        content.len()
    )
}

/// A page's display list replayed by vello draws what the CPU draws: knockout groups (#463),
/// a Multiply in a non-isolated group (blended with what's under it) and a text clip that clips
/// everything away (#465), which the GPU draws from the list's layers and clips.
#[test]
fn knockout_groups_and_empty_text_clips_draw_as_on_the_cpu() {
    if std::env::var_os("READER_TEST_GPU").is_none() {
        return;
    }
    rune_render_core::register_wgsl_compiler();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu { device, queue, adapter: adapter.get_info().name };
    let mut renderer = Renderer::new(&gpu.device).unwrap();
    let target = target_texture(&gpu.device, 64, 64);
    let view = target.create_view(&Default::default());

    let nested = group(true, true, "/ExtGState << /Half << /ca 0.5 >> >>", "/Half gs 0 0 1 rg 24 8 32 48 re f");
    let knockout = page_pdf(
        "/XObject << /G 5 0 R >>",
        "/G Do",
        &[&group(true, true, "/XObject << /C 6 0 R >>", "1 0 0 rg 8 8 32 48 re f /C Do"), &nested],
    );
    // The same in a group smaller than the page, the blue inside a clip of its own: a clip on the
    // GPU is a layer of its own.
    let clipped = page_pdf(
        "/XObject << /G 5 0 R >>",
        "/G Do",
        &[&group(true, true, "/ExtGState << /Half << /ca 0.5 >> >>", "1 0 0 rg 8 8 32 48 re f q 20 4 40 56 re W n /Half gs 0 0 1 rg 24 8 32 48 re f Q")
            .replace("/BBox [0 0 64 64]", "/BBox [2 2 62 62]")],
    );
    let multiply = page_pdf(
        "/XObject << /G 5 0 R >>",
        "1 1 0 rg 0 0 64 64 re f /G Do",
        &[&group(false, false, "/ExtGState << /M << /BM /Multiply >> >>", "/M gs 0 1 1 rg 16 16 32 32 re f")],
    );
    let clip = page_pdf(
        "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>",
        "BT /F1 40 Tf 7 Tr 8 20 Td (  ) Tj ET 1 0 0 rg 0 0 64 64 re f",
        &[],
    );
    // Red alone, the overlap (only the half-opaque blue), blue alone; the multiplied square, the
    // yellow; anywhere on the clipped page.
    const LIGHT_BLUE: [u8; 3] = [127, 127, 255];
    for (name, doc, points) in [
        ("knockout", &knockout, &[(12, 32, [255, 0, 0]), (32, 32, LIGHT_BLUE), (52, 32, LIGHT_BLUE)][..]),
        ("clipped knockout", &clipped, &[(12, 32, [255, 0, 0]), (32, 32, LIGHT_BLUE), (52, 32, LIGHT_BLUE)]),
        ("multiply", &multiply, &[(32, 32, [0, 255, 0]), (4, 4, [255, 255, 0])]),
        ("text clip", &clip, &[(32, 32, [255; 3]), (4, 60, [255; 3])]),
    ] {
        assert!(doc.display_list(0, 1.0, ListOptions::default()).is_some(), "{name}: recorded");
        let cpu = doc.render(&reader_core::RenderRequest::page(0, 1.0), &reader_core::CancelToken::new()).unwrap();
        let scene = PageScene::build_with(doc, 0, 1.0, ListOptions::default()).unwrap();
        renderer.render_complete(&gpu, &view, 64, 64, Color::TRANSPARENT, &[Placement { scene: &scene, transform: Affine::IDENTITY, clip: None }]).unwrap();
        let gpu_px = pixels(&gpu, &target);
        for &(x, y, want) in points {
            let i = (y * 64 + x) * 4;
            let (g, c) = (&gpu_px[i..i + 3], &cpu.data[i..i + 3]);
            let near = |px: &[u8]| px.iter().zip(want).all(|(p, w)| p.abs_diff(w) <= 3);
            assert!(near(g) && near(c), "{name} at ({x}, {y}): GPU {g:?}, CPU {c:?}, want {want:?}");
        }
    }
}
/// A `width` x `height` RGBA readback of `texture`.
fn readback(gpu: &Gpu, texture: &wgpu::Texture, width: u32, height: u32) -> Vec<u8> {
    let row = (width * 4).div_ceil(256) * 256;
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
        texture.size(),
    );
    gpu.queue.submit([enc.finish()]);
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
    gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let mapped = slice.get_mapped_range().unwrap();
    mapped.chunks(row as usize).flat_map(|r| &r[..(width * 4) as usize]).copied().collect()
}

/// Gray-48 images placed edge to edge at x = 4 + 13.3 i (#642): vello antialiased each one's edges,
/// so a join inside a pixel let paper show through (59 to 100 on gray 48), and with each image
/// clipped to its own rectangle the clip's edge again (up to 164). And a luminosity mask whose
/// group has no /CS fades rather than drawing solid (#643; the GPU draws such a page from the CPU's
/// bitmap).
#[test]
fn touching_images_meet_and_a_mask_without_a_colour_space_fades() {
    if std::env::var_os("READER_TEST_GPU").is_none() {
        return;
    }
    rune_render_core::register_wgsl_compiler();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu { device, queue, adapter: adapter.get_info().name };
    let mut renderer = Renderer::new(&gpu.device).unwrap();
    let mut draw = |doc: &Document, scale: f32, list: bool| {
        let scene = PageScene::build_with(doc, 0, scale, ListOptions::default()).unwrap();
        assert_eq!(scene.fallback().is_none(), list);
        let size = (64.0 * scale).ceil() as u32;
        let target = target_texture(&gpu.device, size, size);
        let view = target.create_view(&Default::default());
        let placement = Placement { scene: &scene, transform: Affine::scale(f64::from(scale)), clip: None };
        renderer.render_complete(&gpu, &view, size, size, Color::WHITE, &[placement]).unwrap();
        (readback(&gpu, &target, size, size), size as usize)
    };

    for side in [64, 2] {
        let image = format!(
            "<< /Type /XObject /Subtype /Image /Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length {} >> stream\n{}>\nendstream",
            side * side * 2 + 1,
            "30".repeat(side * side)
        );
        let content: String = (0..4)
            .map(|i| {
                let x = 4.0 + 13.3 * f64::from(i);
                format!("q 13.3 0 0 24 {x:.1} 36 cm /I Do Q q {x:.1} 4 13.3 24 re W n 13.3 0 0 24 {x:.1} 4 cm /I Do Q\n")
            })
            .collect();
        let doc = page_pdf("/XObject << /I 5 0 R >>", &content, &[&image]);
        for scale in [1.0f32, 1.3333, 1.64, 2.58] {
            let (px, width) = draw(&doc, scale, true);
            let s = f64::from(scale);
            let mut lightest = 0;
            for (top, bottom) in [(4.0, 28.0), (36.0, 60.0)] {
                for y in (top * s).ceil() as usize + 1..(bottom * s).floor() as usize - 1 {
                    for x in (4.0 * s).ceil() as usize + 1..(57.2 * s).floor() as usize - 1 {
                        lightest = lightest.max(px[4 * (y * width + x)]);
                    }
                }
            }
            assert!(lightest <= 49, "{side} px images at {scale}x: a join shows {lightest}");
        }
    }

    let fade = "<< /Type /XObject /Subtype /Form /BBox [0 0 64 64] /Group << /S /Transparency >> /Resources << /Shading << /S << /ShadingType 2 /ColorSpace /DeviceGray /Coords [4 0 60 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >> >> /Length 5 >> stream\n/S sh\nendstream";
    let doc = page_pdf("/ExtGState << /M << /SMask << /Type /Mask /S /Luminosity /G 5 0 R >> >> >>", "/M gs 1 0 0 rg 4 20 56 24 re f", &[fade]);
    let (px, width) = draw(&doc, 1.0, false);
    let at = |x: usize| &px[4 * (32 * width + x)..][..3];
    assert!(at(32).iter().zip([255, 127, 127]).all(|(g, w)| g.abs_diff(w) <= 4), "half way: {:?}", at(32));
    assert!(at(8)[1] > 200 && at(56)[1] < 40, "fades: {:?} .. {:?}", at(8), at(56));
}

/// A black image with /Interpolate true whose soft mask (a ring and five bars 1.6 mask pixels
/// thick) has none was enlarged smoothly and its mask with nearest-neighbour, drawing some mask rows
/// twice (#660). Drawn 30 x 20 pt at x 1.3 and 33.3 (the right one's mask with /Interpolate true)
/// at 1.25x and 1.875x: both pictures alike, each bar 0.8 pt thick.
#[test]
fn a_soft_mask_without_interpolate_is_smoothed_with_its_image() {
    if std::env::var_os("READER_TEST_GPU").is_none() {
        return;
    }
    rune_render_core::register_wgsl_compiler();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu { device, queue, adapter: adapter.get_info().name };
    let mut renderer = Renderer::new(&gpu.device).unwrap();

    let mut mask = String::new();
    for y in 0..40 {
        for x in 0..60 {
            let mut covered = 0;
            for j in 0..8 {
                for i in 0..8 {
                    let (u, v) = (f64::from(x) + (f64::from(i) + 0.5) / 8.0, f64::from(y) + (f64::from(j) + 0.5) / 8.0);
                    let r = (u - 18.0).hypot(v - 20.0);
                    if (12.0..15.0).contains(&r) || (u > 38.0 && u < 58.0 && v > 4.0 && v < 36.0 && (v - 4.0) % 7.0 < 1.6) {
                        covered += 1;
                    }
                }
            }
            mask += &format!("{:02x}", (covered * 255 + 32) / 64);
        }
    }
    let mask = |extra: &str| format!("<< /Type /XObject /Subtype /Image /Width 60 /Height 40 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode {extra} /Length {} >> stream\n{mask}>\nendstream", mask.len() + 1);
    for side in [60, 6, 600] {
        let (w, h) = (side, side * 2 / 3);
        let image = |smask: u32| format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode /Interpolate true /SMask {smask} 0 R /Length {} >> stream\n{}>\nendstream", w * h * 2 + 1, "00".repeat(w * h));
        let doc = page_pdf(
            "/XObject << /A 5 0 R /B 6 0 R >>",
            "q 30 0 0 20 1.3 22 cm /A Do Q q 30 0 0 20 33.3 22 cm /B Do Q",
            &[&image(7), &image(8), &mask(""), &mask("/Interpolate true")],
        );
        for scale in [2.5f32, 3.75] {
            let scene = PageScene::build_with(&doc, 0, scale, ListOptions::default()).unwrap();
            assert!(scene.fallback().is_none(), "drawn from the display list");
            let size = (64.0 * scale).ceil() as u32;
            let target = target_texture(&gpu.device, size, size);
            let view = target.create_view(&Default::default());
            let placement = Placement { scene: &scene, transform: Affine::scale(f64::from(scale)), clip: None };
            renderer.render_complete(&gpu, &view, size, size, Color::WHITE, &[placement]).unwrap();
            let px = readback(&gpu, &target, size, size);
            let s = f64::from(scale);
            let gray = |x: usize, y: usize| px[4 * (y * size as usize + x)];
            // The pictures, top-down y 22..42, 32 pt apart.
            let offset = (32.0 * s) as usize;
            let mut most = 0;
            for y in (22.0 * s) as usize..(42.0 * s) as usize {
                for x in (1.3 * s) as usize..(31.3 * s) as usize + 1 {
                    most = most.max(gray(x, y).abs_diff(gray(x + offset, y)));
                }
            }
            assert!(most <= 2, "{side} px image at {scale}x: the pictures differ by {most}");
            for k in 0..5 {
                let top = 22.0 + 0.5 * (4.0 + 7.0 * f64::from(k));
                let x = (25.3 * s) as usize;
                let ink: f64 = (((top - 1.2) * s) as usize..((top + 2.0) * s) as usize).map(|y| f64::from(255 - gray(x, y)) / 255.0).sum();
                let thick = ink / s;
                assert!((0.76..0.88).contains(&thick), "{side} px image at {scale}x: bar {k} is {thick:.2} pt");
            }
        }
    }
}

/// A 400 x 300 white image with a 4-pixel black frame (1.00 pt at 100 x 75 pt), placed four times
/// at integer and fractional point origins (#667): all 16 sides stay evenly ~1.00 pt at 100%,
/// 164% and 258% on the GPU as on the CPU.
#[test]
fn image_edge_frame_thickness_stays_even_at_fractional_placements() {
    if std::env::var_os("READER_TEST_GPU").is_none() {
        return;
    }
    rune_render_core::register_wgsl_compiler();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&Default::default())).unwrap();
    let gpu = Gpu { device, queue, adapter: adapter.get_info().name };
    let mut renderer = Renderer::new(&gpu.device).unwrap();

    let (w, h, f) = (400usize, 300usize, 4usize);
    let mut hex = String::new();
    let push_run = |hex: &mut String, mut n: usize, val: &str| {
        while n > 0 {
            let chunk = n.min(128);
            let code = if chunk == 1 { 0 } else { 257 - chunk };
            hex.push_str(&format!("{code:02x}{val}"));
            n -= chunk;
        }
    };
    for y in 0..h {
        if y < f || y >= h - f {
            push_run(&mut hex, w, "00");
        } else {
            push_run(&mut hex, f, "00");
            push_run(&mut hex, w - 2 * f, "ff");
            push_run(&mut hex, f, "00");
        }
    }
    hex.push_str("80>");
    let at = [(20.0, 120.0), (140.25, 120.25), (20.5, 20.5), (140.9, 20.9)];
    let body: String = at.iter().map(|(x, y)| format!("q 100 0 0 75 {x} {y} cm /I Do Q\n")).collect();
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 260 215] /Contents 4 0 R /Resources << /XObject << /I 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()),
        format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8 /ColorSpace /DeviceGray /Filter [/ASCIIHexDecode /RunLengthDecode] /Length {} >>\nstream\n{hex}\nendstream", hex.len()),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1));
    for off in offsets {
        out.push_str(&format!("{off:010} 00000 n \n"));
    }
    out.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1));
    let doc = Document::from_bytes(out.into_bytes(), None).unwrap();

    for scale in [1.0f32, 1.64, 2.58] {
        let scene = PageScene::build_with(&doc, 0, scale, ListOptions::default()).unwrap();
        assert!(scene.fallback().is_none(), "drawn from the display list at {scale}x");
        let width = (260.0 * scale).ceil() as u32;
        let height = (215.0 * scale).ceil() as u32;
        let target = target_texture(&gpu.device, width, height);
        let view = target.create_view(&Default::default());
        let placement = Placement { scene: &scene, transform: Affine::scale(f64::from(scale)), clip: None };
        renderer.render_complete(&gpu, &view, width, height, Color::WHITE, &[placement]).unwrap();
        let px = readback(&gpu, &target, width, height);
        let s = f64::from(scale);
        let gray = |x: usize, y: usize| f64::from(255 - px[4 * (y * width as usize + x)]) / 255.0;
        let pad = (6.0 * s).ceil() as isize;
        for (i, &(x_pt, y_pdf)) in at.iter().enumerate() {
            let top_pt = 215.0 - (y_pdf + 75.0);
            let bot_pt = 215.0 - y_pdf;
            let mid_x = ((x_pt + 50.0) * s).round() as usize;
            let mid_y = ((top_pt + 37.5) * s).round() as usize;
            for (side, center, vertical) in [
                ("top", top_pt * s, true),
                ("bottom", bot_pt * s, true),
                ("left", x_pt * s, false),
                ("right", (x_pt + 100.0) * s, false),
            ] {
                let c = center.round() as isize;
                let limit = if vertical { height } else { width } as isize;
                let lo = (c - pad).max(0) as usize;
                let hi = (c + pad).min(limit - 1) as usize;
                let ink: f64 = (lo..=hi).map(|p| if vertical { gray(mid_x, p) } else { gray(p, mid_y) }).sum();
                let thick = ink / s;
                assert!(
                    (0.95..=1.08).contains(&thick),
                    "GPU at {scale}x rect {i} {side}: {thick:.3} pt (expected ~1.00 pt)"
                );
            }
        }
    }
}
