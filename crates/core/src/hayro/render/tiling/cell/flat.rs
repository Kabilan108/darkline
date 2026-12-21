//! Box filtering a periodic colour field. Pull the device pixel back into
//! periods, not rounded texture coordinates. A boundary pixel can cover any
//! number of periods plus a phase-dependent remainder.
use super::{Affine, Cell, Point, Raster, Rect, bounds, cut};

pub(super) fn raster(
    raster: &mut Raster<'_>,
    cell: &Cell,
    matrix: Affine,
    poly: &[Point],
    alpha: f64,
) -> Option<()> {
    let to_periods = Affine::scale_non_uniform(1. / cell.step.x, 1. / cell.step.y);
    let mut inverse = to_periods * matrix.inverse();
    // Integrate along the shorter of the two spans, skipping whole periods
    // analytically on the longer axis.
    let [a, b, c, d, ..] = inverse.as_coeffs();
    let swap = a.abs() + c.abs() < b.abs() + d.abs();
    let axes = if swap {
        Affine::new([0., 1., 1., 0., 0., 0.])
    } else {
        Affine::IDENTITY
    };
    inverse = axes * inverse;
    let area = inverse.determinant().abs();
    if !(area.is_finite() && area > 0.) {
        return None;
    }
    let [a, b, c, d, ..] = inverse.as_coeffs();
    let aligned = (b == 0. && c == 0.) || (a == 0. && d == 0.);
    let regions = cell
        .regions
        .iter()
        .map(|(r, ink)| ((axes * to_periods).transform_rect_bbox(*r), ink.mean()))
        .collect::<Vec<_>>();
    let rect = bounds(poly);
    let extent = rect.expand();
    let guard = raster.guard;
    let full = poly.len() == 4
        && [
            rect.origin(),
            Point::new(rect.x1, rect.y0),
            Point::new(rect.x1, rect.y1),
            Point::new(rect.x0, rect.y1),
        ]
        .iter()
        .all(|corner| poly.contains(corner));
    // Only periods crossed by the parallelogram's boundary can differ from
    // the mean. Its four edges cross at most this many unit squares. Below
    // half a channel level the difference isn't resolvable in RGBA8.
    let boundary = 4. + 2. * (a.abs() + b.abs() + c.abs() + d.abs());
    if (!aligned || !full) && boundary * 255. < 0.5 * area {
        raster.paint(poly, cell.mean, alpha);
        return Some(());
    }
    let strips = if aligned && full {
        1
    } else {
        1u64.saturating_add((b.abs() + d.abs()).ceil() as u64)
    };
    let samples = (extent.width() as u64)
        .saturating_mul(regions.len() as u64)
        .saturating_mul(strips);
    let work = samples.div_ceil(256).saturating_mul(extent.height() as u64);
    if work > guard.left() || extent.height() as u64 >= guard.calls_left() {
        return None;
    }
    let mut first = Vec::new();
    let mut second = Vec::new();
    for y in extent.y0 as usize..extent.y1 as usize {
        guard.charge(samples.div_ceil(256));
        for x in extent.x0 as usize..extent.x1 as usize {
            let (left, top) = (x as f64, y as f64);
            let complete =
                full && left >= rect.x0 && top >= rect.y0 && left + 1. <= rect.x1 && top + 1. <= rect.y1;
            if !complete {
                cut(poly, &mut first, |p| p.x - left);
                cut(&first, &mut second, |p| left + 1. - p.x);
                cut(&second, &mut first, |p| p.y - top);
                cut(&first, &mut second, |p| top + 1. - p.y);
                if second.len() < 3 {
                    continue;
                }
            }
            let p = inverse * Point::new(left, top);
            let dst = &mut raster.buf[y * raster.width + x];
            for &(r, ink) in &regions {
                let u = (p.x - r.x0).rem_euclid(1.);
                let v = (p.y - r.y0).rem_euclid(1.);
                let weight = if !complete {
                    // The parent clips the first/last period. Integrate along the
                    // actual boundary of its contribution to this device pixel.
                    let local = |point: Point| {
                        let (x, y) = (point.x - left, point.y - top);
                        (u + a * x + c * y, v + b * x + d * y)
                    };
                    let mut prev = local(*second.last()?);
                    let mut sum = 0.;
                    for &q in &second {
                        let next = local(q);
                        sum += integral(prev.0, prev.1, next.0 - prev.0, next.1 - prev.1, r);
                        prev = next;
                    }
                    sum.abs()
                } else if aligned {
                    let dx = a + c;
                    let dy = b + d;
                    ((length(u + dx, r.width()) - length(u, r.width()))
                        * (length(v + dy, r.height()) - length(v, r.height())))
                    .abs()
                } else {
                    // Green's theorem in period coordinates. Opposite edges
                    // run in opposite directions; reflection reverses the sign.
                    let edge = |x, y, dx, dy| integral(x, y, dx, dy, r);
                    (edge(u, v, a, b) + edge(u + a, v + b, c, d)
                        - edge(u + c, v + d, a, b)
                        - edge(u, v, c, d))
                    .abs()
                };
                for (dst, src) in dst.iter_mut().zip(ink) {
                    *dst += (src * alpha * weight / area) as f32;
                }
            }
        }
    }
    Some(())
}

// Integral from 0 to x of the periodic indicator [0, width).
fn length(x: f64, width: f64) -> f64 {
    let n = x.floor();
    n * width + (x - n).min(width)
}

// Integral of length: sum the complete periods as an arithmetic progression.
fn primitive(x: f64, width: f64) -> f64 {
    let n = x.floor();
    let r = x - n;
    let active = r.min(width);
    n * width * ((n + 1. - width) * 0.5 + r) + active * (r - active * 0.5)
}

fn integral(x: f64, y: f64, dx: f64, dy: f64, rect: Rect) -> f64 {
    if dy == 0. {
        return 0.;
    }
    if dx == 0. {
        return length(x, rect.width()) * (length(y + dy, rect.height()) - length(y, rect.height()));
    }
    let (lo, hi) = (y.min(y + dy), y.max(y + dy));
    let mut sum = 0.;
    for j in lo.floor() as i64..hi.ceil() as i64 {
        let start = lo.max(j as f64);
        let end = hi.min(j as f64 + rect.height());
        if end > start {
            let f = |t| primitive(x + (t - y) * dx / dy, rect.width());
            sum += f(end) - f(start);
        }
    }
    sum * dy.abs() / dx
}
