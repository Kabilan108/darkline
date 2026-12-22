use super::Renderer;
use hayro_interpret::{CacheKey, Paint};
use hayro_interpret::encode::{EncodedShadingPattern, EncodedShadingType, texture_dimensions};
use hayro_interpret::gradient::SvgGradientKind;
use hayro_interpret::color::{AlphaColor as HayroColor, ColorComponents};
use hayro_interpret::pattern::{Pattern, ShadingPattern};
use hayro_interpret::shading::ShadingType;
use hayro_interpret::util::x_y_advances;
use kurbo::{Affine, BezPath, Point, Rect};
use std::sync::Arc;
use vello_cpu::color::{AlphaColor, DynamicColor, Srgb};
use vello_cpu::peniko::{ColorStop, Gradient, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, PaintType, PixelMetadata, Pixmap, peniko};

/// Texture pixels below which a function shading is sampled on the drawing thread alone.
const SAMPLED_PER_WORKER: usize = 1 << 16;

impl Renderer<'_> {
    pub(super) fn solid_color(&self, rgba: [u8; 4]) -> AlphaColor<Srgb> {
        // A knockout shape is all coverage.
        if self.shape != 0 {
            return AlphaColor::from_rgba8(0, 0, 0, 255);
        }
        let [r, g, b, a] = if self.in_glyph_run {
            self.theme.ink(rgba, true)
        } else {
            self.theme.paint(rgba, false, self.is_highlight())
        };
        AlphaColor::from_rgba8(r, g, b, a)
    }

    fn shading_workers(&self) -> usize {
        #[cfg(all(feature = "threads", not(target_arch = "wasm32")))]
        {
            let workers = usize::from(self.ctx.render_settings().num_threads.max(1));
            if workers > 1 { workers.min(std::thread::available_parallelism().map_or(1, usize::from)) } else { 1 }
        }
        #[cfg(not(all(feature = "threads", not(target_arch = "wasm32"))))]
        { 1 }
    }

    fn sampled_texture(&self, encoded: &EncodedShadingPattern, bbox: Rect) -> (Pixmap, Affine) {
        let (width, height) = texture_dimensions(bbox, 1.0);
        let len = width as usize * height as usize;
        // Starting a thread costs about what a few thousand samples do: a small texture is
        // sampled here (a page of 3,125 function-shaded leaves started up to 7 per leaf, 760 ->
        // 598 ms with them sampled on this thread, the pixels the same).
        let workers = if len < SAMPLED_PER_WORKER { 1 } else { self.shading_workers() };
        let theme = self.theme;
        let cancel = self.global.guard.cancel.as_ref();
        let (image, transform) = if matches!(encoded.shading_type, EncodedShadingType::FunctionBased(_)) {
            let (rows, dx, transform) = encoded.texture_rows(bbox, 1.0);
            let mut image = vec![AlphaColor::<Srgb>::TRANSPARENT.premultiply().to_rgba8(); len];
            // Guarded calculators can take very different paths in adjacent
            // bands. Assign rows as workers finish; row starts still advance
            // in their original order and every worker owns disjoint pixels.
            let queue = std::sync::Mutex::new(rows.zip(image.chunks_exact_mut(width as usize)));
            use hayro_interpret::encode::ModularSpan;
            let draw = || ModularSpan::with_kernel(
                |span| {
                    let level = fearless_simd::Level::new();
                    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
                    let fma = level.as_avx2().is_some();
                    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
                    let fma = cfg!(target_arch = "aarch64");
                    fearless_simd::dispatch!(level, _simd => if fma { span.eval_fma() } else { span.eval() });
                },
                || {
                    let mut shade = theme.texture_mapper();
                    while !cancel.is_some_and(crate::CancelToken::is_cancelled) {
                        let Some((start, row)) = queue.lock().unwrap().next() else { break };
                        let mut dst = row.iter_mut();
                        encoded.sample_row(start, dx, width as usize, |sample| {
                            *dst.next().unwrap() = shade(sample).premultiply().to_rgba8();
                        });
                    }
                },
            );
            crate::par::scope(|scope| {
                for _ in 1..workers.min(height as usize) { scope.spawn(draw); }
                draw();
            });
            (image, transform)
        } else {
            let mut image = Vec::with_capacity(len);
            let mut shade = theme.texture_mapper();
            let (_, _, transform) = encoded.sample_texture(bbox, 1.0, |sample| {
                image.push(shade(sample).premultiply().to_rgba8());
            });
            (image, transform)
        };
        let may_have_transparency = image.iter().any(|pixel| pixel.a != 255);
        let pixmap = Pixmap::from_parts(
            bytemuck::cast_vec(image),
            width as u16,
            height as u16,
            PixelMetadata { may_have_transparency, ..Default::default() },
        );
        (pixmap, transform)
    }

    #[must_use]
    pub(super) fn set_paint(
        &mut self,
        paint: &Paint<'_>,
        path_bbox: impl Fn() -> Rect,
        stroke_coverage: Option<f32>,
    ) -> Option<BezPath> {
        let is_stroke = stroke_coverage.is_some();
        let mut paint_transform = Affine::IDENTITY;
        // A native gradient's: the path transform's inverse and the gradient's device transform.
        let mut gradient_at = None;
        let mut clip_path = None;

        let paint: PaintType = match paint.clone() {
            Paint::Color(c) => self.solid_color(c.to_rgba().to_rgba8()).into(),
            Paint::Pattern(p) => {
                let path_transform = *self.ctx.transform();
                let bbox = {
                    let mut bbox = path_transform.transform_rect_bbox(path_bbox());

                    if is_stroke {
                        // Try to account for stroke in bbox.
                        let (a1, a2) = x_y_advances(&path_transform);
                        let factor = a1.length().max(a2.length()) * self.ctx.stroke().width;
                        bbox = bbox.inflate(factor, factor);
                    }

                    bbox.intersect(Rect::new(
                        0.0,
                        0.0,
                        self.ctx.width() as f64,
                        self.ctx.height() as f64,
                    ))
                };

                match *p {
                    Pattern::Shading(s) => {
                        const NATIVE_GRADIENT_TOLERANCE: f32 = 0.01;

                        clip_path = s.shading.clip_path.clone();
                        if let Some((pixmap, transform)) = mesh_texture(&s, bbox, self.theme, self.shading_workers(), &self.global.guard) {
                            paint_transform = path_transform.inverse() * transform;
                            PaintType::Image(Image {
                                image: ImageSource::Pixmap(pixmap),
                                // Padded, here and for the sampled texture below: the texture covers
                                // the area painted, and repeated, a pixel on its edge was blended with
                                // the opposite edge (black to white left a grey line down its white end).
                                sampler: ImageSampler {
                                    x_extend: peniko::Extend::Pad,
                                    y_extend: peniko::Extend::Pad,
                                    quality: ImageQuality::Medium,
                                    alpha: 1.0,
                                },
                            })
                        } else {
                        let encoded = s.encode();

                        if let EncodedShadingType::RadialAxial(gradient) = &encoded.shading_type
                            && let Some(native) =
                                gradient.as_svg_gradient(&encoded, bbox, NATIVE_GRADIENT_TOLERANCE)
                        {
                            gradient_at = Some((path_transform.inverse(), native.transform));

                            let stops = native
                                .stops
                                .iter()
                                .map(|stop| ColorStop {
                                    offset: stop.offset,
                                    color: DynamicColor::from_alpha_color(self.theme.shade(stop.color)),
                                })
                                .collect::<Vec<_>>();

                            let gradient = match native.kind {
                                SvgGradientKind::Linear { start, end } => {
                                    Gradient::new_linear(start, end)
                                }
                                SvgGradientKind::Radial {
                                    start_center,
                                    start_radius,
                                    end_center,
                                    end_radius,
                                } => Gradient::new_two_point_radial(
                                    start_center,
                                    start_radius,
                                    end_center,
                                    end_radius,
                                ),
                            }
                            .with_extend(peniko::Extend::Pad)
                            .with_stops(stops.as_slice());

                            PaintType::Gradient(gradient)
                        } else {
                            let (pixmap, transform) = self.sampled_texture(&encoded, bbox);
                            paint_transform = path_transform.inverse() * transform;
                            let image = Image {
                                image: ImageSource::Pixmap(Arc::new(pixmap)),
                                sampler: ImageSampler {
                                    x_extend: peniko::Extend::Pad,
                                    y_extend: peniko::Extend::Pad,
                                    quality: ImageQuality::Medium,
                                    alpha: 1.0,
                                },
                            };

                            PaintType::Image(image)
                        }
                        }
                    }
                    Pattern::Tiling(t) => {
                        let (image, transform) = self.tiling_paint(&t, bbox, is_stroke);
                        paint_transform = path_transform.inverse() * transform;

                        PaintType::Image(image)
                    }
                }
            }
        };

        // A shading or pattern drawn into a texture at this scale's pixels: a list keeps its scale.
        if matches!(paint, PaintType::Image(_)) && self.ctx.recording() {
            self.ctx.scale_bound();
        }
        match gradient_at {
            Some((inverse, gradient)) => self.ctx.set_gradient_transform(inverse, gradient),
            None => self.ctx.set_paint_transform(paint_transform),
        }
        // Apply geometric coverage after theme and transfer conversion, including
        // image patterns, gradients and knockout shape passes.
        let paint = match stroke_coverage {
            Some(alpha) if alpha < 1.0 => match paint {
                PaintType::Solid(c) => PaintType::Solid(c.multiply_alpha(alpha)),
                PaintType::Gradient(g) => PaintType::Gradient(g.multiply_alpha(alpha)),
                PaintType::Image(i) => PaintType::Image(i.multiply_alpha(alpha)),
            },
            _ => paint,
        };
        self.ctx.set_paint(paint);

        clip_path
    }
}
/// Points per side of the grid a patch is cut into at most (hayro's own fixed grid).
const PATCH_GRID_MAX: usize = 20;
/// Device pixels per grid step of a patch: smaller patches get fewer triangles.
const PATCH_STEP_PX: f64 = 3.0;

/// A mesh shading (types 4 to 7) drawn straight into a texture over `bbox` (device pixels):
/// patches outside `bbox` are skipped, each patch is cut into as many triangles as its size on
/// screen needs, and pixels are written as triangles are rasterised. hayro's `encode` keeps every
/// triangle of the mesh and a hash-map entry per device pixel it covers, whatever is drawn: a
/// transit map's mesh took 1.1 GB at a quarter scale. `None` for other shadings.
fn mesh_texture(
    s: &ShadingPattern,
    bbox: Rect,
    theme: crate::PageTheme,
    workers: usize,
    guard: &super::Guard,
) -> Option<(Arc<Pixmap>, Affine)> {
    // A soft mask can repeat a mesh that is still queued on the parent
    // canvas. Its child canvas is serial. Borrow the exact same sampling
    // when possible, without keeping either canvas's pixels alive.
    let draw = || {
        let pixels = draw_mesh(s, bbox, theme, workers, guard.cancel.as_ref())?;
        // Never cache a cancelled draw or signal "unsupported" to the
        // caller, which would start sampling the mesh from scratch.
        guard.check_cancelled();
        Some(Arc::new(pixels))
    };
    let pixmap = if let ShadingType::LatticeMesh { lattice, function: None } = s.shading.shading_type.as_ref()
        && s.shading.background.is_none() && s.transfer_function.is_none()
    {
        lattice.texture((s.cache_key(), bbox.cache_key(), theme), draw)?
    } else {
        draw()?
    };
    Some((pixmap, Affine::translate((bbox.x0, bbox.y0))))
}

fn draw_mesh(
    s: &ShadingPattern,
    bbox: Rect,
    theme: crate::PageTheme,
    workers: usize,
    cancel: Option<&crate::CancelToken>,
) -> Option<Pixmap> {
    let function = match s.shading.shading_type.as_ref() {
        ShadingType::TriangleMesh { function, .. }
        | ShadingType::LatticeMesh { function, .. }
        | ShadingType::CoonsPatchMesh { function, .. }
        | ShadingType::TensorProductPatchMesh { function, .. } => function,
        _ => return None,
    };
    let (w, h) = texture_dimensions(bbox, 1.0);
    let space = &s.shading.color_space;
    // As hayro's `EncodedShadingPattern::sample`: opacity, then the transfer function.
    let mapper = || {
        let mut shade_pixel = theme.texture_mapper();
        move |c: HayroColor| {
            let mut k = c.components();
            k[3] *= s.opacity;
            if let Some(tf) = &s.transfer_function {
                k = tf.apply(&HayroColor::new(k)).components();
            }
            shade_pixel(k).premultiply().to_rgba8()
        }
    };
    let mut finish = mapper();
    let background = finish(s.shading.background.as_ref().map_or(HayroColor::TRANSPARENT, |b| space.to_rgba(b, 1.0)));
    let mut px = vec![background; w as usize * h as usize];
    let visible = |r: Rect| r.x1 >= bbox.x0 && r.x0 <= bbox.x1 && r.y1 >= bbox.y0 && r.y0 <= bbox.y1;
    let m = s.matrix;
    #[cfg(not(all(feature = "threads", target_has_atomic = "64", not(target_arch = "wasm32"))))]
    let _ = workers;
    #[cfg(all(feature = "threads", target_has_atomic = "64", not(target_arch = "wasm32")))]
    if workers > 1
        && let ShadingType::LatticeMesh { lattice, function: None } = s.shading.shading_type.as_ref()
    {
        use std::sync::{
            Mutex,
            atomic::{AtomicU64, Ordering},
            mpsc::sync_channel,
        };
        let budget = hayro_interpret::hayro_syntax::max_decoded_len().saturating_sub((w as usize * h as usize).saturating_mul(8));
        let workers = workers.min(lattice.worker_bytes().map_or(0, |bytes| budget / bytes));
        if workers > 1 {
            // Source rows can fold back over each other. The greatest
            // triangle ordinal wins even when workers finish out of
            // order; use one extra word per texel, no per-worker images.
            let packed: Vec<_> = (0..w as usize * h as usize).map(|_| AtomicU64::new(0)).collect();
            // Let inflation start the next pair while a raster worker
            // finishes its current pair. Consecutive pairs share one row.
            let (send, recv) = sync_channel::<(u32, Arc<[u8]>, Arc<[u8]>)>(workers - 1);
            let recv = Arc::new(Mutex::new(recv));
            crate::par::scope(|scope| {
                for _ in 1..workers {
                    let recv = Arc::clone(&recv);
                    let packed = &packed;
                    scope.spawn(move || {
                        let mut rows = Default::default();
                        let mut finish = mapper();
                        loop {
                            let pair = recv.lock().unwrap().recv();
                            let Ok((mut id, a, b)) = pair else { break };
                            if cancel.is_some_and(crate::CancelToken::is_cancelled) {
                                continue;
                            }
                            lattice.pair_triangles(m, [&a, &b], &mut rows, |a, b, c| {
                                if visible(Rect::from_points(a.point, b.point).union_pt(c.point)) {
                                    raster_triangle(bbox, w, h, (a.point, &a.colors), (b.point, &b.colors), (c.point, &c.colors), |index, comps| {
                                        let rgba = finish(space.to_rgba(comps, 1.0));
                                        let word = (u64::from(id) << 32) | u64::from(bytemuck::cast::<_, u32>(rgba));
                                        packed[index].fetch_max(word, Ordering::Relaxed);
                                    });
                                }
                                id += 1;
                            });
                        }
                    });
                }
                drop(recv);
                lattice.row_pairs(|first, a, b| !cancel.is_some_and(crate::CancelToken::is_cancelled) && send.send((first, a, b)).is_ok());
                drop(send);
            });
            for (dst, src) in px.iter_mut().zip(packed) {
                let word = src.into_inner();
                if word != 0 {
                    *dst = bytemuck::cast(word as u32);
                }
            }
            return Some(mesh_pixmap(px, w, h));
        }
    }
    let mut out = [0.0f32; 16];
    let mut shade = |comps: &[f32]| match function {
        Some(f) => {
            let n = f.num_outputs().min(out.len());
            f.eval(comps, &mut out[..n]).map(|_| finish(space.to_rgba(&out[..n], 1.0)))
        }
        None => Some(finish(space.to_rgba(comps, 1.0))),
    };
    let mut fill = |a: (Point, &[f32]), b: (Point, &[f32]), c: (Point, &[f32])| {
        raster_triangle(bbox, w, h, a, b, c, |index, components| {
            if let Some(p) = shade(components) {
                px[index] = p;
            }
        });
    };
    // A patch (its unit square mapped to pattern space, and its colors at a unit point): cut
    // into a grid fine enough for its size on screen, then two triangles per cell.
    let mut patch = |control: &[Point], map: &dyn Fn(Point) -> Point, colors: &dyn Fn(Point) -> ColorComponents| {
        let r = control.iter().map(|p| m * *p).fold(Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN), |r, p| r.union_pt(p));
        if !visible(r) {
            return;
        }
        let steps = ((r.width().max(r.height()) / PATCH_STEP_PX).ceil() as usize).clamp(1, PATCH_GRID_MAX - 1);
        let n = steps + 1;
        let at = |i: usize, j: usize| {
            let uv = Point::new(i as f64 / steps as f64, j as f64 / steps as f64);
            (m * map(uv), colors(uv))
        };
        let grid: Vec<(Point, ColorComponents)> = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| at(i, j)).collect();
        for i in 0..steps {
            for j in 0..steps {
                let (p00, p10, p01, p11) = (&grid[i * n + j], &grid[(i + 1) * n + j], &grid[i * n + j + 1], &grid[(i + 1) * n + j + 1]);
                fill((p00.0, &p00.1), (p10.0, &p10.1), (p01.0, &p01.1));
                fill((p10.0, &p10.1), (p11.0, &p11.1), (p01.0, &p01.1));
            }
        }
    };
    match s.shading.shading_type.as_ref() {
        ShadingType::TriangleMesh { triangles, .. } => {
            for t in triangles {
                let (a, b, c) = (m * t.p0.point, m * t.p1.point, m * t.p2.point);
                let r = Rect::from_points(a, b).union_pt(c);
                if visible(r) {
                    fill((a, &t.p0.colors), (b, &t.p1.colors), (c, &t.p2.colors));
                }
            }
        }
        ShadingType::LatticeMesh { lattice, .. } => {
            lattice.for_each_triangle(m, |a, b, c| {
                if !cancel.is_some_and(crate::CancelToken::is_cancelled) && visible(Rect::from_points(a.point, b.point).union_pt(c.point)) {
                    fill((a.point, &a.colors), (b.point, &b.colors), (c.point, &c.colors));
                }
            });
        }
        ShadingType::CoonsPatchMesh { patches, .. } => {
            for p in patches {
                patch(&p.control_points, &|uv| p.map_coordinate(uv), &|uv| p.interpolate(uv));
            }
        }
        ShadingType::TensorProductPatchMesh { patches, .. } => {
            for p in patches {
                patch(&p.control_points, &|uv| p.map_coordinate(uv), &|uv| p.interpolate(uv));
            }
        }
        _ => return None,
    }
    Some(mesh_pixmap(px, w, h))
}

fn mesh_pixmap(px: Vec<vello_cpu::color::PremulRgba8>, w: u32, h: u32) -> Pixmap {
    let transparent = px.iter().any(|p| p.a != 255);
    Pixmap::from_parts(bytemuck::cast_vec(px), w as u16, h as u16, PixelMetadata { may_have_transparency: transparent, ..Default::default() })
}

#[inline]
fn raster_triangle(bbox: Rect, w: u32, h: u32, a: (Point, &[f32]), b: (Point, &[f32]), c: (Point, &[f32]), mut put: impl FnMut(usize, &[f32])) {
    let area = (b.0.x - a.0.x) * (c.0.y - a.0.y) - (b.0.y - a.0.y) * (c.0.x - a.0.x);
    if area.abs() < 1e-9 {
        return;
    }
    let x0 = (a.0.x.min(b.0.x).min(c.0.x) - bbox.x0).floor().max(0.0) as i64;
    let x1 = ((a.0.x.max(b.0.x).max(c.0.x) - bbox.x0).ceil() as i64).min(w as i64);
    let y0 = (a.0.y.min(b.0.y).min(c.0.y) - bbox.y0).floor().max(0.0) as i64;
    let y1 = ((a.0.y.max(b.0.y).max(c.0.y) - bbox.y0).ceil() as i64).min(h as i64);
    for y in y0..y1 {
        let py = bbox.y0 + y as f64 + 0.5;
        for x in x0..x1 {
            let px_ = bbox.x0 + x as f64 + 0.5;
            let wa = ((b.0.x - px_) * (c.0.y - py) - (b.0.y - py) * (c.0.x - px_)) / area;
            let wb = ((c.0.x - px_) * (a.0.y - py) - (c.0.y - py) * (a.0.x - px_)) / area;
            let wc = 1.0 - wa - wb;
            if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                continue;
            }
            let index = y as usize * w as usize + x as usize;
            let mix = |ca: f32, cb: f32, cc: f32| (wa * ca as f64 + wb * cb as f64 + wc * cc as f64) as f32;
            if let ([ar, ag, ab], [br, bg, bb], [cr, cg, cb]) = (a.1, b.1, c.1) {
                put(index, &[mix(*ar, *br, *cr), mix(*ag, *bg, *cg), mix(*ab, *bb, *cb)]);
            } else {
                let comps: ColorComponents = a.1.iter().zip(b.1).zip(c.1).map(|((&ca, &cb), &cc)| mix(ca, cb, cc)).collect();
                put(index, &comps);
            }
        }
    }
}
