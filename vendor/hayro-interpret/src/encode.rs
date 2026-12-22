//! Encoding shading patterns for easy sampling.

use crate::color::{AlphaColor, ColorComponents, ColorSpace};
use crate::function::MAX_COMPONENTS;
use crate::interpret::state::ActiveTransferFunction;
use crate::pattern::ShadingPattern;
use crate::shading::{ShadingFunction, ShadingType, Triangle};
use crate::util::x_y_advances;
use kurbo::{Affine, Point, Rect};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// A shading pattern that was encoded so it can be sampled.
#[derive(Clone, Debug)]
pub struct EncodedShadingPattern {
    /// The base transform of the shading pattern.
    pub base_transform: Affine,
    pub(crate) color_space: ColorSpace,
    pub(crate) background_color: AlphaColor,
    /// The encoded shading type.
    pub shading_type: EncodedShadingType,
    pub(crate) opacity: f32,
    pub(crate) transfer_function: Option<ActiveTransferFunction>,
}

/// The encoded shading type.
#[derive(Clone, Debug)]
pub enum EncodedShadingType {
    /// Function-based shading.
    FunctionBased(EncodedFunctionBasedShading),
    /// Axial or radial shading.
    RadialAxial(EncodedRadialAxialShading),
    /// Mesh-based shading sampled into device pixels.
    Sampled(EncodedSampledShading),
    /// Empty dummy shading.
    Dummy(EncodedDummyShading),
}

/// Encoded function-based shading.
#[derive(Clone, Debug)]
pub struct EncodedFunctionBasedShading {
    pub(crate) domain: Rect,
    pub(crate) function: ShadingFunction,
}

/// Encoded axial or radial shading.
#[derive(Clone, Debug)]
pub struct EncodedRadialAxialShading {
    pub(crate) function: ShadingFunction,
    pub(crate) params: RadialAxialParams,
    pub(crate) domain: [f32; 2],
    pub(crate) extend: [bool; 2],
}

/// Encoded sampled mesh shading.
#[derive(Clone, Debug)]
pub struct EncodedSampledShading {
    pub(crate) samples: Arc<FxHashMap<(u16, u16), ColorComponents>>,
    pub(crate) function: Option<ShadingFunction>,
}

/// Encoded dummy shading.
#[derive(Clone, Debug)]
pub struct EncodedDummyShading;

/// A shading that was rasterized into a texture.
pub struct ShadingTexture {
    /// The straight (non-premultiplied) RGBA8 pixel data, row-major.
    pub data: Vec<u8>,
    /// The width of the texture in pixels.
    pub width: u32,
    /// The height of the texture in pixels.
    pub height: u32,
    /// The transform from texture space to the space of the rasterized
    /// bounding box.
    pub transform: Affine,
    /// Whether any pixel of the texture is not fully opaque.
    pub has_transparency: bool,
}

/// Return the texture dimensions [`EncodedShadingPattern::sample_texture`]
/// uses for the given bounding box and scale factor.
///
/// Exposed so that callers can bound the size of the resulting texture
/// before sampling.
pub fn texture_dimensions(bbox: Rect, scale: f32) -> (u32, u32) {
    (
        (bbox.width() as f32 * scale).max(1.0).ceil() as u32,
        (bbox.height() as f32 * scale).max(1.0).ceil() as u32,
    )
}

impl EncodedShadingPattern {
    /// Sample the shading at the given position.
    #[inline]
    pub fn sample(&self, pos: Point) -> [f32; 4] {
        self.shading_type
            .eval(pos, self.background_color, &self.color_space)
            .map(|v| self.finish(v))
            .unwrap_or([0.0; 4])
    }

    fn finish(&self, color: AlphaColor) -> [f32; 4] {
        let mut components = color.components();
        components[3] *= self.opacity;
        if let Some(tf) = &self.transfer_function {
            return tf.apply(&AlphaColor::new(components)).components();
        }
        components
    }

    /// First sample of each row, horizontal step and texture transform. Advance
    /// incrementally even when sampling rows in parallel: reassociating these
    /// additions can move a coordinate across a calculator's branch boundary.
    pub fn texture_rows(
        &self,
        bbox: Rect,
        scale: f32,
    ) -> (impl Iterator<Item = Point> + use<>, kurbo::Vec2, Affine) {
        let (_, height) = texture_dimensions(bbox, scale);
        let inv_scale = 1.0 / scale as f64;
        let (dx, dy) = x_y_advances(&(Affine::scale(inv_scale) * self.base_transform));
        let mut point = self.base_transform
            * Affine::translate((0.5 * inv_scale, 0.5 * inv_scale))
            * Point::new(bbox.x0, bbox.y0);
        let rows = (0..height).map(move |_| {
            let start = point;
            point += dy;
            start
        });
        (
            rows,
            dx,
            Affine::translate((bbox.x0, bbox.y0)) * Affine::scale(inv_scale),
        )
    }

    /// Sample one row of the grid returned by [`Self::texture_rows`].
    pub fn sample_row(
        &self,
        mut point: Point,
        dx: kurbo::Vec2,
        width: usize,
        mut f: impl FnMut([f32; 4]),
    ) {
        let EncodedShadingType::FunctionBased(shading) = &self.shading_type else {
            for _ in 0..width {
                f(self.sample(point));
                point += dx;
            }
            return;
        };

        let channels = shading.function.num_outputs();
        if channels == 0 {
            for _ in 0..width {
                f(self.sample(point));
                point += dx;
            }
            return;
        }
        let mut input = Vec::with_capacity(width * 2);
        let mut output = Vec::with_capacity(width * channels);
        let mut remaining = width;
        while remaining > 0 {
            if !shading.domain.contains(point) {
                f(self.finish(self.background_color));
                point += dx;
                remaining -= 1;
                continue;
            }
            input.clear();
            while remaining > 0 && shading.domain.contains(point) {
                input.extend([point.x as f32, point.y as f32]);
                point += dx;
                remaining -= 1;
            }
            output.resize(input.len() / 2 * channels, 0.0);
            if shading.function.eval_pairs(&input, &mut output).is_some() {
                for components in output.chunks_exact(channels) {
                    f(self.finish(self.color_space.to_rgba(components, 1.0)));
                }
            } else {
                // One invalid sample must not blank the rest of the span.
                for pair in input.chunks_exact(2) {
                    let components = &mut output[..channels];
                    let color = shading
                        .function
                        .eval(pair, components)
                        .map(|()| self.finish(self.color_space.to_rgba(components, 1.0)));
                    f(color.unwrap_or([0.0; 4]));
                }
            }
        }
    }

    /// Sample the shading on a pixel grid covering `bbox`, with `scale`
    /// pixels per unit of `bbox`.
    ///
    /// The callback is invoked once per pixel in row-major order with the
    /// straight (non-premultiplied) RGBA sample, letting callers apply their
    /// own conversion. Returns the dimensions of the grid (see
    /// [`texture_dimensions`]) and the transform from grid space to the space
    /// of `bbox`. No size cap is applied — callers that need to bound the
    /// texture size should check [`texture_dimensions`] first.
    pub fn sample_texture(
        &self,
        bbox: Rect,
        scale: f32,
        mut f: impl FnMut([f32; 4]),
    ) -> (u32, u32, Affine) {
        let (width, height) = texture_dimensions(bbox, scale);
        let (rows, dx, transform) = self.texture_rows(bbox, scale);
        for start in rows {
            self.sample_row(start, dx, width as usize, &mut f);
        }
        (width, height, transform)
    }

    /// Rasterize the shading into a straight (non-premultiplied) RGBA8
    /// texture covering `bbox`, with `scale` pixels per unit of `bbox`.
    ///
    /// See [`sample_texture`](Self::sample_texture) for the grid semantics.
    pub fn render_texture(&self, bbox: Rect, scale: f32) -> ShadingTexture {
        let (width, height) = texture_dimensions(bbox, scale);
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        let mut has_transparency = false;

        let (_, _, transform) = self.sample_texture(bbox, scale, |sample| {
            let converted = [
                (sample[0] * 255.0 + 0.5) as u8,
                (sample[1] * 255.0 + 0.5) as u8,
                (sample[2] * 255.0 + 0.5) as u8,
                (sample[3] * 255.0 + 0.5) as u8,
            ];

            has_transparency |= converted[3] != 255;
            data.extend_from_slice(&converted);
        });

        ShadingTexture {
            data,
            width,
            height,
            transform,
            has_transparency,
        }
    }
}

impl ShadingPattern {
    /// Encode the shading pattern.
    pub fn encode(&self) -> EncodedShadingPattern {
        let base_transform;

        let shading_type = match self.shading.shading_type.as_ref() {
            ShadingType::FunctionBased {
                domain,
                matrix,
                function,
            } => {
                base_transform = (self.matrix * *matrix).inverse();
                encode_function_shading(domain, function)
            }
            ShadingType::RadialAxial {
                coords,
                domain,
                function,
                extend,
                axial,
            } => {
                let (encoded, initial_transform) =
                    encode_axial_shading(*coords, *domain, function, *extend, *axial);

                base_transform = initial_transform * self.matrix.inverse();

                encoded
            }
            ShadingType::TriangleMesh {
                triangles,
                function,
            } => {
                let full_transform = self.matrix;
                let samples = sample_triangles(triangles, full_transform);

                base_transform = Affine::IDENTITY;

                EncodedShadingType::Sampled(EncodedSampledShading {
                    samples: Arc::new(samples),
                    function: function.clone(),
                })
            }
            ShadingType::LatticeMesh { lattice, function } => {
                let mut samples = FxHashMap::default();
                lattice.for_each_triangle(self.matrix, |a, b, c| {
                    sample_triangle(&mut samples, &Triangle::new(a.clone(), b.clone(), c.clone()));
                });
                base_transform = Affine::IDENTITY;

                EncodedShadingType::Sampled(EncodedSampledShading {
                    samples: Arc::new(samples),
                    function: function.clone(),
                })
            }
            ShadingType::CoonsPatchMesh { patches, function } => {
                let mut triangles = vec![];
                for patch in patches {
                    patch.to_triangles(&mut triangles);
                }

                let full_transform = self.matrix;
                let samples = sample_triangles(&triangles, full_transform);

                base_transform = Affine::IDENTITY;

                EncodedShadingType::Sampled(EncodedSampledShading {
                    samples: Arc::new(samples),
                    function: function.clone(),
                })
            }
            ShadingType::TensorProductPatchMesh { patches, function } => {
                let mut triangles = vec![];
                for patch in patches {
                    patch.to_triangles(&mut triangles);
                }

                let full_transform = self.matrix;
                let samples = sample_triangles(&triangles, full_transform);

                base_transform = Affine::IDENTITY;

                EncodedShadingType::Sampled(EncodedSampledShading {
                    samples: Arc::new(samples),
                    function: function.clone(),
                })
            }
            ShadingType::Dummy => {
                base_transform = Affine::IDENTITY;

                EncodedShadingType::Dummy(EncodedDummyShading)
            }
        };

        let color_space = self.shading.color_space.clone();

        let background_color = self
            .shading
            .background
            .as_ref()
            .map(|b| color_space.to_rgba(b, 1.0))
            .unwrap_or(AlphaColor::TRANSPARENT);

        EncodedShadingPattern {
            color_space,
            background_color,
            shading_type,
            base_transform,
            opacity: self.opacity,
            transfer_function: self.transfer_function.clone(),
        }
    }
}

fn encode_axial_shading(
    coords: [f32; 6],
    domain: [f32; 2],
    function: &ShadingFunction,
    extend: [bool; 2],
    is_axial: bool,
) -> (EncodedShadingType, Affine) {
    let initial_transform;

    let params = if is_axial {
        let [x_0, y_0, x_1, y_1, _, _] = coords;

        initial_transform = ts_from_line_to_line(
            Point::new(x_0 as f64, y_0 as f64),
            Point::new(x_1 as f64, y_1 as f64),
            Point::ZERO,
            Point::new(1.0, 0.0),
        );

        RadialAxialParams::Axial
    } else {
        let [x_0, y_0, r0, x_1, y_1, r_1] = coords;

        initial_transform = Affine::translate((-x_0 as f64, -y_0 as f64));
        let new_x1 = x_1 - x_0;
        let new_y1 = y_1 - y_0;

        let p1 = Point::new(new_x1 as f64, new_y1 as f64);
        let r = Point::new(r0 as f64, r_1 as f64);

        RadialAxialParams::Radial { p1, r }
    };

    (
        EncodedShadingType::RadialAxial(EncodedRadialAxialShading {
            function: function.clone(),
            params,
            domain,
            extend,
        }),
        initial_transform,
    )
}

fn sample_triangles(
    triangles: &[Triangle],
    transform: Affine,
) -> FxHashMap<(u16, u16), ColorComponents> {
    let mut map = FxHashMap::default();

    for t in triangles {
        let t = {
            let p0 = transform * t.p0.point;
            let p1 = transform * t.p1.point;
            let p2 = transform * t.p2.point;

            let mut v0 = t.p0.clone();
            v0.point = p0;
            let mut v1 = t.p1.clone();
            v1.point = p1;
            let mut v2 = t.p2.clone();
            v2.point = p2;

            Triangle::new(v0, v1, v2)
        };

        sample_triangle(&mut map, &t);
    }

    map
}

fn sample_triangle(map: &mut FxHashMap<(u16, u16), ColorComponents>, t: &Triangle) {
    let bbox = t.bounding_box();
    for y in (bbox.y0.floor() as u16)..(bbox.y1.ceil() as u16) {
        for x in (bbox.x0.floor() as u16)..(bbox.x1.ceil() as u16) {
            let point = Point::new(x as f64, y as f64);
            if t.contains_point(point) {
                map.insert((x, y), t.interpolate(point));
            }
        }
    }
}

fn encode_function_shading(domain: &[f32; 4], function: &ShadingFunction) -> EncodedShadingType {
    let domain = Rect::new(
        domain[0] as f64,
        domain[2] as f64,
        domain[1] as f64,
        domain[3] as f64,
    );

    EncodedShadingType::FunctionBased(EncodedFunctionBasedShading {
        domain,
        function: function.clone(),
    })
}

#[derive(Clone, Debug)]
pub(crate) enum RadialAxialParams {
    Axial,
    Radial { p1: Point, r: Point },
}

impl EncodedShadingType {
    pub(crate) fn eval(
        &self,
        pos: Point,
        bg_color: AlphaColor,
        color_space: &ColorSpace,
    ) -> Option<AlphaColor> {
        match self {
            Self::FunctionBased(EncodedFunctionBasedShading { domain, function }) => {
                if !domain.contains(pos) {
                    Some(bg_color)
                } else {
                    let mut out = [0.0; MAX_COMPONENTS];
                    let out = &mut out[..function.num_outputs()];
                    function.eval(&[pos.x as f32, pos.y as f32], out)?;
                    // TODO: Clamp out-of-range values.
                    Some(color_space.to_rgba(out, 1.0))
                }
            }
            Self::RadialAxial(EncodedRadialAxialShading {
                function,
                params,
                domain,
                extend,
            }) => {
                let (t0, t1) = (domain[0], domain[1]);

                let mut t = match params {
                    RadialAxialParams::Axial => pos.x as f32,
                    RadialAxialParams::Radial { p1, r } => {
                        radial_pos(&pos, p1, *r, extend[0], extend[1]).unwrap_or(f32::MIN)
                    }
                };

                if t == f32::MIN {
                    return Some(bg_color);
                }

                if t < 0.0 {
                    if extend[0] {
                        t = 0.0;
                    } else {
                        return Some(bg_color);
                    }
                } else if t > 1.0 {
                    if extend[1] {
                        t = 1.0;
                    } else {
                        return Some(bg_color);
                    }
                }

                let t = t0 + (t1 - t0) * t;

                let mut val = [0.0; MAX_COMPONENTS];
                let val = &mut val[..function.num_outputs()];
                function.eval(&[t], val)?;

                Some(color_space.to_rgba(val, 1.0))
            }
            Self::Sampled(EncodedSampledShading { samples, function }) => {
                let sample_point = (pos.x as u16, pos.y as u16);

                if let Some(color) = samples.get(&sample_point) {
                    if let Some(function) = function {
                        let mut val = [0.0; MAX_COMPONENTS];
                        let val = &mut val[..function.num_outputs()];
                        function.eval(color, val)?;
                        Some(color_space.to_rgba(val, 1.0))
                    } else {
                        Some(color_space.to_rgba(color, 1.0))
                    }
                } else {
                    Some(bg_color)
                }
            }
            Self::Dummy(_) => Some(AlphaColor::TRANSPARENT),
        }
    }
}

fn ts_from_line_to_line(src1: Point, src2: Point, dst1: Point, dst2: Point) -> Affine {
    let unit_to_line1 = unit_to_line(src1, src2);
    let line1_to_unit = unit_to_line1.inverse();
    let unit_to_line2 = unit_to_line(dst1, dst2);

    unit_to_line2 * line1_to_unit
}

fn unit_to_line(p0: Point, p1: Point) -> Affine {
    Affine::new([
        p1.y - p0.y,
        p0.x - p1.x,
        p1.x - p0.x,
        p1.y - p0.y,
        p0.x,
        p0.y,
    ])
}

fn radial_pos(
    pos: &Point,
    p1: &Point,
    r: Point,
    min_extend: bool,
    max_extend: bool,
) -> Option<f32> {
    let r0 = r.x as f32;
    let dx = p1.x as f32;
    let dy = p1.y as f32;
    let dr = r.y as f32 - r0;

    let px = pos.x as f32;
    let py = pos.y as f32;

    let a = dx * dx + dy * dy - dr * dr;
    let b = -2.0 * (px * dx + py * dy + r0 * dr);
    let c = px * px + py * py - r0 * r0;

    let discriminant = b * b - 4.0 * a * c;

    // No solution available.
    if discriminant < 0.0 {
        return None;
    }

    if a.abs() < 1e-6 {
        if b.abs() < 1e-6 {
            return None;
        }

        let t = -c / b;

        if (!min_extend && t < 0.0) || (!max_extend && t > 1.0) {
            return None;
        }

        let r_t = r0 + dr * t;
        if r_t < 0.0 {
            return None;
        }

        return Some(t);
    }

    let sqrt_d = discriminant.sqrt();
    let t1 = (-b - sqrt_d) / (2.0 * a);
    let t2 = (-b + sqrt_d) / (2.0 * a);

    let max = t1.max(t2);
    let mut take_max = Some(max);
    let min = t1.min(t2);
    let mut take_min = Some(min);

    if (!min_extend && min < 0.0) || r0 + dr * min < 0.0 {
        take_min = None;
    }

    if (!max_extend && max > 1.0) || r0 + dr * max < 0.0 {
        take_max = None;
    }

    match (take_min, take_max) {
        (Some(_), Some(max)) => Some(max),
        (Some(min), None) => Some(min),
        (None, Some(max)) => Some(max),
        (None, None) => None,
    }
}

#[derive(Debug)]
pub(crate) struct Product {
    pub(crate) a: u16,
    pub(crate) b: u16,
    pub(crate) add: u16,
    pub(crate) dest: u16,
    pub(crate) bias: f32,
    pub(crate) divisor: f32,
    pub(crate) reciprocal: f32,
}

impl Product {
    #[inline(always)]
    fn run(&self, regs: &mut [[f32; 128]]) {
        let a = &regs[self.a as usize];
        let b = &regs[self.b as usize];
        let c = &regs[self.add as usize];
        // n/d < 2^22: rounding the reciprocal and multiply introduces
        // < 1/2 unit of absolute error. Rounding to nearest with the
        // binary32 unit-spacing binade therefore gives floor or ceil.
        // A single masked correction restores the nonnegative remainder.
        regs[self.dest as usize] = std::array::from_fn(|i| {
            let n = a[i] * b[i] + self.bias + c[i];
            let q = (n * self.reciprocal + 8388608.0) - 8388608.0;
            let r = n - q * self.divisor;
            if r < 0.0 { r + self.divisor } else { r }
        });
    }
}

// Consecutive reduced squares that alternate two registers can keep
// both values live across instructions. A centred residue is sufficient
// until either register escapes: all operations here preserve congruence.
#[derive(Debug)]
pub(crate) struct SquareChain {
    biases: Vec<f32>,
}

impl SquareChain {
    pub(crate) fn compile(terms: &[Product]) -> Option<Self> {
        let first = terms.first()?;
        let d = first.divisor;
        let mut x = first.a;
        let mut y = first.add;
        if x == y || terms.len() <= 2 {
            return None;
        }
        for t in terms {
            if t.a != x || t.b != x || t.add != y || t.dest != y || t.divisor != d {
                return None;
            }
            std::mem::swap(&mut x, &mut y);
        }
        Some(Self { biases: terms[2..].iter().map(|t| t.bias).collect() })
    }

    #[inline(always)]
    fn run(&self, terms: &[Product], regs: &mut [[f32; 128]]) {
        // The first two reductions establish |x|, |y| <= d-1, even
        // when the incoming integers were larger than the modulus.
        terms[0].run(regs);
        terms[1].run(regs);
        let t = &terms[2];
        let d = t.divisor;
        let inv = t.reciprocal;
        // Leave enough vector registers for both live inputs and the
        // products. A 128-wide packet spills on 128-bit NEON.
        const WIDTH: usize = if cfg!(target_arch = "aarch64") {
            64
        } else {
            128
        };
        let last = terms.last().unwrap();
        for base in (0..128).step_by(WIDTH) {
            let mut x = *regs[t.a as usize][base..].first_chunk::<WIDTH>().unwrap();
            let mut y = *regs[t.add as usize][base..].first_chunk::<WIDTH>().unwrap();
            // Product::compile proved (d-1)^2 + bias + (d-1) + d <= 2^24
            // for these terms. Signed intermediates obey the same magnitude
            // bound. The rounded quotient is within one of the true quotient,
            // so the next integral residue is again strictly between -d and d.
            for &bias in &self.biases {
                let next = std::array::from_fn(|i| {
                    let n = x[i].mul_add(x[i], y[i] + bias);
                    let q = (n * inv).round_ties_even();
                    q.mul_add(-d, n)
                });
                y = x;
                x = next;
            }
            let canonical = |r: f32| if r < 0.0 { r + d } else { r + 0.0 };
            regs[last.dest as usize][base..base + WIDTH].copy_from_slice(&x.map(canonical));
            regs[last.a as usize][base..base + WIDTH].copy_from_slice(&y.map(canonical));
        }
    }
}

/// A packet of independently evaluated, range-checked integer expressions.
/// Render backends can inline the entire packet into their native SIMD
/// dispatch without requiring a target-specific build of the interpreter.
pub struct ModularSpan<'a> {
    pub(crate) terms: &'a [Product],
    pub(crate) chain: Option<&'a SquareChain>,
    pub(crate) regs: &'a mut [[f32; 128]],
}

type Kernel = fn(ModularSpan<'_>);
thread_local! {
    static KERNEL: std::cell::Cell<Kernel> = const {std::cell::Cell::new(|span| span.eval())};
}

impl ModularSpan<'_> {
    /// Install a vectorized evaluator for this worker only, restoring the
    /// previous one on return or unwind.
    pub fn with_kernel(kernel: Kernel, draw: impl FnOnce()) {
        struct Restore(Kernel);
        impl Drop for Restore {
            fn drop(&mut self) {
                KERNEL.set(self.0);
            }
        }
        let _restore = Restore(KERNEL.replace(kernel));
        draw();
    }

    pub(crate) fn dispatch(self) {
        KERNEL.get()(self);
    }

    /// Evaluate using the CPU features enabled at the call site.
    #[inline(always)]
    pub fn eval(self) {
        for term in self.terms {
            term.run(self.regs);
        }
    }

    /// Like `eval`, for workers with native fused multiply-add and
    /// vector rounding. Other workers avoid scalar library calls.
    #[inline(always)]
    pub fn eval_fma(self) {
        if let Some(chain) = self.chain {
            chain.run(self.terms, self.regs);
        } else {
            self.eval();
        }
    }
}
