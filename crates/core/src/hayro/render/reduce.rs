//! Axis-aligned images whose sample grid doesn't line up with the page.
//! Resizing to an integer size and then transforming that bitmap either filters
//! twice (interpolated) or skips a row/column (nearest). Instead centre each
//! Hermite kernel on the device pixel that will actually display its result.

use fearless_simd::Level;
use hayro_interpret::{ImageData, LumaData};
use kurbo::{Affine, Rect};
use vello_cpu::{PixelMetadata, Pixmap};

// Minimum edge overlap painted by `aliasing_threshold = Some(1)` (vello_cpu rounds
// `coverage * 255 + 0.5`, and GPU `aliased_rect` uses `(1 - 0.5) / 255`).
const LEAST: f64 = 0.5 / 255.0;

// Keep the transform in f64 through the multiplication: 1600 * 0.3f32
// is just over 480. Allow for roundoff in the division by the source size.
pub(super) fn extent(pixels: u32, scale: f64) -> f64 {
    let size = f64::from(pixels) * scale;
    let nearest = size.round();
    if (size - nearest).abs() <= size * f64::EPSILON {
        nearest
    } else {
        size
    }
}

/// Snaps a rectilinear image transform outward to the whole device pixels that
/// `aliasing_threshold = Some(1)` covers (matching MuPDF's `fz_gridfit_matrix`
/// and PDFium's `GetOuterRect`). Mapping the image evenly across that whole
/// pixel box keeps edge lines and letters from thickening by up to a pixel
/// through `Extend::Pad` while preserving full-pixel coverage where touching
/// images meet (#642). Non-rectilinear transforms and images narrower than a
/// pixel are returned unchanged.
pub(super) fn gridfit(transform: Affine, width: u32, height: u32) -> Affine {
    if width == 0 || height == 0 {
        return transform;
    }
    let [a, b, c, d, x, y] = transform.as_coeffs();
    if ![a, b, c, d, x, y].iter().all(|v| v.is_finite()) {
        return transform;
    }
    let snap_axis = |origin: f64, span: f64, pixels: u32| -> Option<(f64, f64)> {
        let size = extent(pixels, span.abs());
        if size < 1.0 {
            return None;
        }
        let end = origin + size.copysign(span);
        let (lo, hi) = (origin.min(end), origin.max(end));
        let (left, right) = ((lo + LEAST).floor(), (hi - LEAST).ceil());
        let snapped = right - left;
        if !(snapped >= 1.0 && snapped.is_finite()) {
            return None;
        }
        let new_scale = (snapped / f64::from(pixels)).copysign(span);
        let new_origin = if span > 0.0 { left } else { right };
        Some((new_scale, new_origin))
    };
    if b == 0.0 && c == 0.0 && a != 0.0 && d != 0.0 {
        let Some((na, nx)) = snap_axis(x, a, width) else {
            return transform;
        };
        let Some((nd, ny)) = snap_axis(y, d, height) else {
            return transform;
        };
        Affine::new([na, 0.0, 0.0, nd, nx, ny])
    } else if a == 0.0 && d == 0.0 && b != 0.0 && c != 0.0 {
        let Some((nb, ny)) = snap_axis(y, b, width) else {
            return transform;
        };
        let Some((nc, nx)) = snap_axis(x, c, height) else {
            return transform;
        };
        Affine::new([0.0, nb, nc, 0.0, nx, ny])
    } else {
        transform
    }
}

/// With an `alpha` of the image's size (a soft mask, a colour key) the colour is premultiplied
/// in place, and only once the image is known to go on the grid. Hermite's weights are never
/// negative and sum to 256, and colour and alpha round the same way, so the reduced colour
/// never exceeds its alpha.
pub(super) fn on_grid(image: &mut ImageData, alpha: Option<&LumaData>, transform: Affine, night: bool, level: Level) -> Option<(Pixmap, Affine, Rect)> {
    let (w, h, pixels) = match image {
        ImageData::Rgb(i) => (i.width, i.height, i.data.len() / 3),
        ImageData::Luma(i) => (i.width, i.height, i.data.len()),
    };
    if u64::from(w) * u64::from(h) != pixels as u64 {
        return None;
    }
    if let Some(a) = alpha && (a.width != w || a.height != h || a.data.len() != pixels) {
        return None;
    }
    let alpha = alpha.map(|a| &a.data[..]);
    grid(w, h, transform, alpha.is_some(), |horizontal, vertical| {
        if let Some(alpha) = alpha {
            match image {
                ImageData::Rgb(i) => super::image::premultiply_with_alpha::<3>(level, &mut i.data, alpha),
                ImageData::Luma(i) => super::image::premultiply_with_alpha::<1>(level, &mut i.data, alpha),
            }
        }
        Some(fearless_simd::dispatch!(level, _simd => match image {
            ImageData::Rgb(i) => reduce::<3>(&i.data, alpha, w as usize, horizontal, vertical, false),
            ImageData::Luma(i) => reduce::<1>(&i.data, alpha, w as usize, horizontal, vertical, night),
        }))
    })
}

/// A soft mask of another size than its image, as the image's coverage: black premultiplied by
/// the mask, for a `DestIn` layer.
pub(super) fn mask_on_grid(mask: &LumaData, transform: Affine, level: Level) -> Option<(Pixmap, Affine, Rect)> {
    let (w, h) = (mask.width, mask.height);
    if u64::from(w) * u64::from(h) != mask.data.len() as u64 {
        return None;
    }
    grid(w, h, transform, true, |horizontal, vertical| {
        let mut out = fearless_simd::dispatch!(level, _simd => reduce::<1>(&mask.data, None, w as usize, horizontal, vertical, false));
        for p in out.as_chunks_mut::<4>().0 {
            *p = [0, 0, 0, p[0]];
        }
        Some(out)
    })
}

fn grid(
    w: u32,
    h: u32,
    transform: Affine,
    transparent: bool,
    render: impl FnOnce(&Axis, &Axis) -> Option<Vec<u8>>,
) -> Option<(Pixmap, Affine, Rect)> {
    let [a, b, c, d, x, y] = transform.as_coeffs();
    // One unit of a fixed-point weight is 1/256. Leave reductions finer
    // than that, enlargements, flips and rotations to the general scaler.
    let reduction = 1.0 / 256.0..1.0;
    if b != 0.0 || c != 0.0 || !reduction.contains(&a) || !reduction.contains(&d) {
        return None;
    }
    let (width, height) = (extent(w, a), extent(h, d));
    let fits = 1.0..=f64::from(u16::MAX / 2);
    if !fits.contains(&width) || !fits.contains(&height)
        || width >= f64::from(w) || height >= f64::from(h)
    {
        return None;
    }

    // Cover every whole device pixel the image touches (matching `aliasing_threshold = Some(1)`
    // and GPU `aliased_rect`), mapping the source evenly across those pixels so `Extend::Pad`
    // never repeats edge texels into partial edge pixels.
    let left = (x + LEAST).floor();
    let top = (y + LEAST).floor();
    let cols_f = (x + width - LEAST).ceil() - left;
    let rows_f = (y + height - LEAST).ceil() - top;
    if !fits.contains(&cols_f) || !fits.contains(&rows_f) {
        return None;
    }
    let cols = cols_f as u16;
    let rows = rows_f as u16;
    let scale_x = f64::from(cols) / f64::from(w);
    let scale_y = f64::from(rows) / f64::from(h);
    if !reduction.contains(&scale_x)
        || !reduction.contains(&scale_y)
        || cols as usize * rows as usize * 4 > hayro_interpret::hayro_syntax::max_decoded_len()
    {
        return None;
    }
    let bounds = Rect::new(0.0, 0.0, f64::from(cols), f64::from(rows));
    let horizontal = Axis::new(w, cols, scale_x);
    let vertical = Axis::new(h, rows, scale_y);
    let pixels = render(&horizontal, &vertical)?;
    let metadata = PixelMetadata { may_have_transparency: transparent, ..Default::default() };
    Some((Pixmap::from_parts(pixels, cols, rows, metadata), Affine::translate((left, top)), bounds))
}

/// Forward-only equivalent of `reduce`: accumulate each input row into the
/// overlapping vertical kernels, rounding only after all their taps. The same
/// horizontal pass then sees exactly the same fixed-point values as before.
pub(super) fn streamed(
    image: &hayro_interpret::RasterImage<'_>,
    transform: Affine,
    level: Level,
    guard: &super::Guard,
) -> Option<(Pixmap, Affine, Rect)> {
    let rows = image.flate_rows()?;
    let (w, h) = (image.width(), image.height());
    grid(w, h, transform, false, |x, y| {
        let mut out = vec![0; x.starts.len() * y.starts.len() * 4];
        let mut dest = out.chunks_exact_mut(x.starts.len() * 4);
        let mut sums: Vec<Vec<u16>> = Vec::new();
        let mut first = 0;
        let mut line = 0usize;
        let visit = |image: &ImageData| {
            guard.check_cancelled();
            let (src, channels) = match image {
                ImageData::Rgb(i) => (&i.data, 3),
                ImageData::Luma(i) => (&i.data, 1),
            };
            // A radius-one kernel normally contributes to two scanlines.
            // Widen the source once for both, keeping padded or clipped taps
            // on the same path as a single nonzero kernel.
            let mut pending: Option<(usize, u16)> = None;
            for i in first..y.starts.len() {
                let Some(tap) = line.checked_sub(y.starts[i]) else { break };
                let j = i - first;
                if j == sums.len() {
                    sums.push(vec![128; src.len() + x.taps * channels]);
                }
                let weight = y.weights[i * y.taps + tap];
                if weight == 0 { continue; }
                if let Some((prev, w0)) = pending.take() {
                    let (left, right) = sums.split_at_mut(j);
                    fearless_simd::dispatch!(level, _simd => accumulate_pair(&mut left[prev], &mut right[0], src, w0, weight));
                } else {
                    pending = Some((j, weight));
                }
            }
            if let Some((j, weight)) = pending {
                fearless_simd::dispatch!(level, _simd => accumulate(&mut sums[j], src, weight));
            }
            line += 1;
            while first < y.starts.len() && (line == h as usize || line == y.starts[first] + y.taps) {
                let dst = dest.next().unwrap();
                fearless_simd::dispatch!(level, _simd => if channels == 3 {
                    horizontal::<3>(&sums[0], x, x.taps, false, dst);
                } else {
                    horizontal::<1>(&sums[0], x, x.taps, false, dst);
                });
                sums[0].fill(128);
                sums.rotate_left(1);
                first += 1;
            }
        };
        #[cfg(feature = "threads")]
        if rows.packed_len() > hayro_interpret::hayro_syntax::max_decoded_len() as u64 {
            let cancel = guard.clone();
            hayro_interpret::hayro_syntax::FlateRows::parallel_reduction(move || cancel.check_cancelled(), || rows.for_each(visit))?;
            return Some(out);
        }
        rows.for_each(visit)?;
        Some(out)
    })
}

#[inline(always)]
fn accumulate(row: &mut [u16], src: &[u8], weight: u16) {
    for (sum, &v) in row.iter_mut().zip(src) {
        *sum += u16::from(v) * weight;
    }
}

#[inline(always)]
fn accumulate_pair(a: &mut [u16], b: &mut [u16], src: &[u8], w0: u16, w1: u16) {
    for ((a, b), &v) in a.iter_mut().zip(b).zip(src) {
        *a += u16::from(v) * w0;
        *b += u16::from(v) * w1;
    }
}

struct Axis {
    starts: Vec<usize>,
    weights: Vec<u16>,
    taps: usize,
}

impl Axis {
    fn new(src: u32, dst: u16, scale: f64) -> Self {
        // Radius one in device space. Pad the kernels with zeros to a
        // common even stride to unroll the inner loop once per scanline.
        let taps = ((2.0 / scale).ceil() as usize).next_multiple_of(2);
        let mut starts = Vec::with_capacity(dst as usize);
        let mut weights = vec![0; taps * dst as usize];
        let mut cumulative = vec![0.0; taps];
        for (i, kernel) in weights.chunks_exact_mut(taps).enumerate() {
            let centre = i as f64 + 0.5;
            let start = ((centre - 1.0) / scale + 0.5).floor().max(0.0) as usize;
            starts.push(start);
            let count = taps.min(src as usize - start);
            let mut sum = 0.0;
            for (j, v) in cumulative[..count].iter_mut().enumerate() {
                let t = (((start + j) as f64 + 0.5) * scale - centre).abs().min(1.0);
                sum += (1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t);
                *v = sum;
            }
            // Round cumulative coverage, not individual taps. Weights sum
            // to 256 even at clipped edges: white stays white and u16 suffices.
            let mut prev = 0;
            for (weight, v) in kernel.iter_mut().zip(&cumulative[..count]) {
                let next = (v * 256.0 / sum).round() as u16;
                *weight = next - prev;
                prev = next;
            }
        }
        Self { starts, weights, taps }
    }
}

// Inline into the SIMD dispatch so the contiguous row sums vectorise at the
// machine's native width. Only a single filtered scanline lives at a time.
#[inline(always)]
fn reduce<const N: usize>(src: &[u8], alpha: Option<&[u8]>, width: usize, x: &Axis, y: &Axis, night: bool) -> Vec<u8> {
    let stride = width * N;
    let mut row = vec![0u16; stride + x.taps * N];
    let mut coverage = vec![0u16; alpha.map_or(0, |_| width + x.taps)];
    // A masked gray image gets the paper's tint in proportion to its alpha, below.
    let tint = night && alpha.is_none();
    let mut out = vec![0; x.starts.len() * y.starts.len() * 4];
    for ((&start, weights), dst) in y.starts.iter().zip(y.weights.chunks_exact(y.taps)).zip(out.chunks_exact_mut(x.starts.len() * 4)) {
        vertical(src, stride, start, weights, &mut row);
        // Specialise the common widths; wider kernels use the same loop.
        match x.taps {
            4 => horizontal::<N>(&row, x, 4, tint, dst),
            6 => horizontal::<N>(&row, x, 6, tint, dst),
            8 => horizontal::<N>(&row, x, 8, tint, dst),
            10 => horizontal::<N>(&row, x, 10, tint, dst),
            taps => horizontal::<N>(&row, x, taps, tint, dst),
        }
        if let Some(alpha) = alpha {
            vertical(alpha, width, start, weights, &mut coverage);
            opacity(&coverage, x, night, dst);
        }
    }
    out
}

#[inline(always)]
fn vertical(src: &[u8], stride: usize, start: usize, weights: &[u16], row: &mut [u16]) {
    let mut lines = src[start * stride..].chunks_exact(stride);
    let (groups, tail) = weights[..weights.len().min(lines.len())].as_chunks::<4>();
    row.fill(128);
    // Accumulate four source rows together to avoid reloading the sums per tap.
    for &[w0, w1, w2, w3] in groups {
        let a = lines.next().unwrap();
        let b = lines.next().unwrap();
        let c = lines.next().unwrap();
        let d = lines.next().unwrap();
        for (i, sum) in row[..stride].iter_mut().enumerate() {
            *sum += a[i] as u16 * w0 + b[i] as u16 * w1 + c[i] as u16 * w2 + d[i] as u16 * w3;
        }
    }
    for (line, &weight) in lines.zip(tail) {
        for (sum, &v) in row.iter_mut().zip(line) {
            *sum += u16::from(v) * weight;
        }
    }
}

/// The alpha of a row `horizontal` filled with premultiplied colour, with a gray image's paper
/// tint at night as `draw_image` adds it to a resized one.
#[inline(always)]
fn opacity(row: &[u16], x: &Axis, night: bool, dst: &mut [u8]) {
    for ((&first, weights), p) in x.starts.iter().zip(x.weights.chunks_exact(x.taps)).zip(dst.as_chunks_mut::<4>().0) {
        let mut sum = 128u16;
        for (&value, &weight) in row[first..][..x.taps].iter().zip(weights) {
            sum += (value >> 8) * weight;
        }
        let a = (sum >> 8) as u8;
        p[3] = a;
        if night {
            p[2] = p[2].saturating_add(((2 * u16::from(a) + 127) / 255) as u8).min(a);
        }
    }
}

#[inline(always)]
fn horizontal<const N: usize>(row: &[u16], x: &Axis, taps: usize, night: bool, dst: &mut [u8]) {
    for ((&first, weights), p) in x.starts.iter().zip(x.weights.chunks_exact(taps)).zip(dst.as_chunks_mut::<4>().0) {
        let pixels = &row[first * N..][..taps * N];
        *p = if N == 3 {
            // Independent reductions let LLVM widen successive taps
            // (including deinterleaving RGB loads on NEON). As in the
            // vertical pass, even a white kernel fits in 16 bits.
            let [mut r, mut g, mut b] = [128u16; 3];
            for (&[red, green, blue], &weight) in pixels.as_chunks::<3>().0.iter().zip(weights) {
                r += (red >> 8) * weight;
                g += (green >> 8) * weight;
                b += (blue >> 8) * weight;
            }
            [(r >> 8) as u8, (g >> 8) as u8, (b >> 8) as u8, 255]
        } else {
            let mut sum = 128u16;
            for (&value, &weight) in pixels.iter().zip(weights) {
                sum += (value >> 8) * weight;
            }
            let g = (sum >> 8) as u8;
            [g, g, g.saturating_add(if night { 2 } else { 0 }), 255]
        };
    }
}
