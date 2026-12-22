use super::{Renderer, reduce};
use fearless_simd::{Level, Select, Simd, SimdBase, SimdInto, mask8x32, u8x32, u16x16};
use hayro_interpret::util::x_y_advances;
use hayro_interpret::{CacheKey, FillRule, ImageData, ImageDrawProps, LumaData, Paint, RgbData};
use kurbo::{Affine, BezPath, Rect};
use rustc_hash::FxHashMap;
use pic_scale::{
    ImageSize, ImageStore, ImageStoreMut, PicScaleError, Resampling, ResamplingFunction, Scaler,
};
use std::sync::Arc;
use vello_cpu::peniko::{Compose, Fill, ImageQuality, ImageSampler, Mix};
use vello_cpu::{Image, ImageSource, Mask, PixelMetadata, Pixmap, peniko};

// Previously, we used `CatmullRom`. The problem with that one is that it
// can have negative weights. If we pass a premultiplied buffer to
// `pic-scale`, it can happen that any of the RGB variants end up
// slightly larger than the alpha channel, leading to pixel artifacts when
// rendering. In order to avoid having to do another pass over the buffer
// to clamp, we instead use Hermite, which has similar quality but doesn't
// have this problem.
pub(super) const RESAMPLING_FUNCTION: ResamplingFunction = ResamplingFunction::Hermite;

#[derive(Clone, Copy)]
enum ImagePixelFormat {
    Luma,
    Rgb,
    PremultipliedRgba,
}

struct SolidColorImage {
    color: [u8; 3],
    width: u32,
    height: u32,
    interpolate: bool,
}

enum RenderImageData {
    Rgb(RgbData),
    Luma(LumaData, bool),
    Solid(SolidColorImage),
}

impl From<ImageData> for RenderImageData {
    fn from(value: ImageData) -> Self {
        match value {
            ImageData::Rgb(rgb) => Self::Rgb(rgb),
            ImageData::Luma(luma) => Self::Luma(luma, false),
        }
    }
}

impl From<RgbData> for RenderImageData {
    fn from(value: RgbData) -> Self {
        Self::Rgb(value)
    }
}

impl RenderImageData {
    fn width(&self) -> u32 {
        match self {
            Self::Rgb(d) => d.width,
            Self::Luma(d, _) => d.width,
            Self::Solid(d) => d.width,
        }
    }

    fn height(&self) -> u32 {
        match self {
            Self::Rgb(d) => d.height,
            Self::Luma(d, _) => d.height,
            Self::Solid(d) => d.height,
        }
    }

    fn interpolate(&self) -> bool {
        match self {
            Self::Rgb(d) => d.interpolate,
            Self::Luma(d, _) => d.interpolate,
            Self::Solid(d) => d.interpolate,
        }
    }
}

/// Raster images a render draws more than once, decoded for a target size: kept from the
/// second draw (an image drawn once isn't copied), at most `DECODED_IMAGES_BYTES` of them. A
/// slide drew one 2x2 image with a 34862x4332 1-bit soft mask 40 times, each decoding and
/// reducing the mask's 151 M pixels again: 16 ms a draw, 0.65 s for the page.
#[derive(Default)]
pub(super) struct DecodedImages {
    images: FxHashMap<(u128, u32, u32), Option<(ImageData, Option<LumaData>)>>,
    bytes: usize,
}

const DECODED_IMAGES_BYTES: usize = 32 << 20;

fn decoded_bytes(image: &ImageData, alpha: Option<&LumaData>) -> usize {
    let color = match image {
        ImageData::Luma(l) => l.data.len(),
        ImageData::Rgb(r) => r.data.len(),
    };
    color + alpha.map_or(0, |a| a.data.len())
}

impl Renderer<'_> {
    fn draw_image_with_alpha_mask(&mut self, image_data: RenderImageData, alpha_data: LumaData) {
        let img_width = image_data.width();
        let img_height = image_data.height();
        let image_transform = *self.ctx.transform();
        let mask_transform = image_transform
            * Affine::scale_non_uniform(
                img_width as f64 / alpha_data.width as f64,
                img_height as f64 / alpha_data.height as f64,
            );
        let mask_image = SolidColorImage {
            color: [0; 3],
            width: alpha_data.width,
            height: alpha_data.height,
            interpolate: alpha_data.interpolate,
        };

        self.ctx.push_layer(None, None, None, None, None);
        self.ctx.set_transform(image_transform);
        self.draw_image(image_data, None);

        self.ctx.push_layer(
            None,
            Some(peniko::BlendMode::new(Mix::Normal, Compose::DestIn)),
            None,
            None,
            None,
        );
        self.ctx.set_transform(mask_transform);
        // Note that there is a circle between `draw_image` and `draw_image_with_alpha_mask`,
        // but `draw_image_with_alpha_mask` is only called if the dimensions or interpolate
        // values between alpha_data and rgb_data don't match. Here we use a
        // `SolidColorImage` so it doesn't affect it.
        self.draw_image(RenderImageData::Solid(mask_image), Some(alpha_data));
        self.ctx.pop_layer();
        self.ctx.pop_layer();
        self.ctx.set_transform(image_transform);
    }

    fn draw_image(&mut self, image_data: impl Into<RenderImageData>, alpha_data: Option<LumaData>) {
        let image_data = image_data.into();
        let cur_transform = *self.ctx.transform();
        let mut additional_transform = Affine::IDENTITY;

        let (x, y) = x_y_advances(&cur_transform);
        let mut img_width = image_data.width();
        let mut img_height = image_data.height();
        let interpolate = image_data.interpolate() || self.global.force_image_interpolation;

        if let Some(a) = &alpha_data
            && (a.width != img_width
                || a.height != img_height
                || (a.interpolate || self.global.force_image_interpolation) != interpolate)
        {
            return self.draw_image_with_alpha_mask(image_data, alpha_data.unwrap());
        }

        let mut quality = if interpolate {
            ImageQuality::Medium
        } else {
            ImageQuality::Low
        };

        let has_alpha = alpha_data.is_some();
        let mut may_have_transparency = has_alpha;
        let width = reduce::extent(img_width, x.length());
        let height = reduce::extent(img_height, y.length());
        let needs_resize = width < f64::from(img_width) || height < f64::from(img_height);
        let (new_width, new_height) = if needs_resize {
            let w = (width.ceil() as u32).clamp(1, u32::from(u16::MAX / 2));
            let h = (height.ceil() as u32).clamp(1, u32::from(u16::MAX / 2));
            if self.in_type3_glyph {
                quality = ImageQuality::High;
            }
            (w, h)
        } else {
            (img_width, img_height)
        };

        // For luma images without alpha, we can resize as single-channel and
        // expand to RGBA afterwards, which is ~4x faster.
        let mut needs_premultiplication = has_alpha;
        let mut rgba_data = if matches!(&image_data, RenderImageData::Solid(_)) && has_alpha {
            let RenderImageData::Solid(solid) = image_data else {
                unreachable!()
            };
            let alpha = alpha_data.unwrap();

            let alpha_data = if !needs_resize {
                alpha.data
            } else {
                let resized_alpha = resize_image_data(
                    &self.global.scaler,
                    alpha.data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                    ImagePixelFormat::Luma,
                );
                additional_transform = Affine::scale_non_uniform(
                    img_width as f64 / new_width as f64,
                    img_height as f64 / new_height as f64,
                );
                img_width = new_width;
                img_height = new_height;
                resized_alpha
            };

            let [r, g, b] = solid.color;
            alpha_data
                .iter()
                .flat_map(|a| [r, g, b, *a])
                .collect::<Vec<_>>()
        } else if matches!(&image_data, RenderImageData::Luma(..)) && !has_alpha {
            // We cannot lift this up due to borrowing issues.
            let RenderImageData::Luma(luma, night) = image_data else {
                unreachable!()
            };

            let luma_data = if !needs_resize {
                luma.data
            } else {
                let resized = resize_image_data(
                    &self.global.scaler,
                    luma.data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                    ImagePixelFormat::Luma,
                );
                additional_transform = Affine::scale_non_uniform(
                    img_width as f64 / new_width as f64,
                    img_height as f64 / new_height as f64,
                );
                img_width = new_width;
                img_height = new_height;
                resized
            };

            let mut out = vec![0; luma_data.len() * 4];
            for (out, g) in out.as_chunks_mut::<4>().0.iter_mut().zip(&luma_data) {
                *out = [*g, *g, *g + if night { 2 } else { 0 }, 255];
            }
            out
        } else if matches!(&image_data, RenderImageData::Luma(..)) && has_alpha {
            let RenderImageData::Luma(luma, night) = image_data else {
                unreachable!()
            };
            let alpha = alpha_data.unwrap();

            if !needs_resize {
                luma.data
                    .iter()
                    .zip(&alpha.data)
                    .flat_map(|(g, a)| [*g, *g, *g + if night { 2 } else { 0 }, *a])
                    .collect::<Vec<_>>()
            } else {
                let mut resized = downscale_with_alpha::<1>(
                    self.global.level,
                    &self.global.scaler,
                    luma.data,
                    alpha.data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                );
                if night {
                    for px in resized.as_chunks_mut::<4>().0 {
                        px[2] = px[2].saturating_add(((2 * u16::from(px[3]) + 127) / 255) as u8).min(px[3]);
                    }
                }
                additional_transform = Affine::scale_non_uniform(
                    img_width as f64 / new_width as f64,
                    img_height as f64 / new_height as f64,
                );
                img_width = new_width;
                img_height = new_height;
                needs_premultiplication = false;
                resized
            }
        } else if matches!(&image_data, RenderImageData::Rgb(_)) && needs_resize {
            let RenderImageData::Rgb(rgb) = image_data else {
                unreachable!()
            };

            let resized = if let Some(alpha) = alpha_data {
                needs_premultiplication = false;
                downscale_with_alpha::<3>(
                    self.global.level,
                    &self.global.scaler,
                    rgb.data,
                    alpha.data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                )
            } else {
                let resized = resize_image_data(
                    &self.global.scaler,
                    rgb.data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                    ImagePixelFormat::Rgb,
                );
                resized
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                    .collect::<Vec<_>>()
            };
            additional_transform = Affine::scale_non_uniform(
                img_width as f64 / new_width as f64,
                img_height as f64 / new_height as f64,
            );
            img_width = new_width;
            img_height = new_height;
            resized
        } else {
            let (rgb_data, alpha_data) = match image_data {
                RenderImageData::Rgb(rgb) => (rgb.data, alpha_data.map(|a| a.data)),
                RenderImageData::Luma(luma, night) => {
                    let mut rgb = vec![0; luma.data.len() * 3];
                    for (rgb, g) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(&luma.data) {
                        *rgb = [*g, *g, *g + if night { 2 } else { 0 }];
                    }
                    (rgb, alpha_data.map(|a| a.data))
                }
                RenderImageData::Solid(solid) => {
                    let rgb = solid
                        .color
                        .repeat(solid.width as usize * solid.height as usize);
                    (rgb, alpha_data.map(|a| a.data))
                }
            };

            let mut rgba_data = match alpha_data {
                None => rgb_data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                    .collect::<Vec<_>>(),
                Some(alpha) => rgb_data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .zip(alpha)
                    .flat_map(|(rgb, a)| [rgb[0], rgb[1], rgb[2], a])
                    .collect::<Vec<_>>(),
            };

            if !needs_resize {
                rgba_data
            } else {
                premultiply_rgba(self.global.level, &mut rgba_data);

                needs_premultiplication = false;
                let resized = resize_image_data(
                    &self.global.scaler,
                    rgba_data,
                    img_width,
                    img_height,
                    new_width,
                    new_height,
                    ImagePixelFormat::PremultipliedRgba,
                );
                additional_transform = Affine::scale_non_uniform(
                    img_width as f64 / new_width as f64,
                    img_height as f64 / new_height as f64,
                );
                img_width = new_width;
                img_height = new_height;
                resized
            }
        };

        if needs_premultiplication {
            premultiply_rgba(self.global.level, &mut rgba_data);
        }

        // The problem is that by default, when applying a bilinear or bicubic scaling, we will
        // sample pixels using an extend (pad/reflect/repeat). For glyphs, this is undesirable
        // as the glyphs will look very bold. Therefore, for glyphs it is more desirable to sample
        // a transparent pixel when reaching the border. Thus, we wrap glyphs in a transparent frame
        // of pixel width 2.
        if self.in_type3_glyph {
            let row_bytes = img_width as usize * 4;
            let padded_row = row_bytes + 16;
            let mut padded_image = vec![0; padded_row * (img_height as usize + 4)];
            for (dst, src) in padded_image
                .chunks_exact_mut(padded_row)
                .skip(2)
                .zip(rgba_data.chunks_exact(row_bytes))
            {
                dst[8..8 + row_bytes].copy_from_slice(src);
            }
            img_width += 4;
            img_height += 4;
            additional_transform *= Affine::translate((-2.0, -2.0));
            may_have_transparency = true;

            rgba_data = padded_image;
        }

        let pixmap = Pixmap::from_parts(
            rgba_data,
            img_width as u16,
            img_height as u16,
            PixelMetadata {
                may_have_transparency,
                ..Default::default()
            },
        );

        self.draw_pixmap(
            Arc::new(pixmap),
            quality,
            cur_transform * additional_transform,
            Rect::new(0.0, 0.0, img_width as f64, img_height as f64),
        );
    }

    /// Draws a reduced image 1:1 on the device pixel grid (`reduce`), with its soft mask or colour
    /// key, rather than resizing it and then filtering the result again. A mask of another size
    /// is reduced on its own and applied as `draw_image_with_alpha_mask` applies it.
    fn draw_on_grid(&mut self, image: &mut ImageData, alpha: &mut Option<LumaData>, transform: Affine, night: bool) -> bool {
        let level = self.global.level;
        let (width, height) = (image.width(), image.height());
        let Some(mask) = alpha.as_ref().filter(|a| (a.width, a.height) != (width, height)) else {
            let Some((pixmap, at, bounds)) = reduce::on_grid(image, alpha.as_ref(), transform, night, level) else {
                return false;
            };
            self.ctx.scale_bound();
            self.draw_pixmap(Arc::new(pixmap), ImageQuality::Low, at, bounds);
            return true;
        };
        let Some((pixmap, at, bounds)) = reduce::on_grid(image, None, transform, night, level) else {
            return false;
        };
        let mask_transform = transform
            * Affine::scale_non_uniform(width as f64 / mask.width as f64, height as f64 / mask.height as f64);
        self.ctx.scale_bound();
        self.ctx.push_layer(None, None, None, None, None);
        self.draw_pixmap(Arc::new(pixmap), ImageQuality::Low, at, bounds);
        self.ctx.push_layer(None, Some(peniko::BlendMode::new(Mix::Normal, Compose::DestIn)), None, None, None);
        if let Some((pixmap, at, bounds)) = reduce::mask_on_grid(mask, mask_transform, level) {
            self.draw_pixmap(Arc::new(pixmap), ImageQuality::Low, at, bounds);
        } else if let Some(mask) = alpha.take() {
            // An enlarged mask goes through the scaler.
            self.ctx.set_transform(mask_transform);
            let solid = SolidColorImage { color: [0; 3], width: mask.width, height: mask.height, interpolate: mask.interpolate };
            self.draw_image(RenderImageData::Solid(solid), Some(mask));
        }
        self.ctx.pop_layer();
        self.ctx.pop_layer();
        true
    }

    fn draw_pixmap(&mut self, pixmap: Arc<Pixmap>, quality: ImageQuality, transform: Affine, bounds: Rect) {
        let image = Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend: peniko::Extend::Pad,
                y_extend: peniko::Extend::Pad,
                quality,
                alpha: 1.0,
            },
        };

        self.ctx.set_transform(transform);
        self.ctx.set_paint(image);
        self.ctx.fill_rect(&bounds);
    }

    /// The part of an image (`local`, in its pixels) that `transform` puts on the target, two
    /// pixels wider for filtering, when that's at most half the image.
    fn visible_window(&self, transform: Affine, local: Rect) -> Option<[u32; 4]> {
        let target = Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64);
        let r = transform.inverse().transform_rect_bbox(target).inflate(2.0, 2.0).intersect(local);
        let r = Rect::new(r.x0.floor(), r.y0.floor(), r.x1.ceil(), r.y1.ceil());
        (r.area() > 0.0 && r.area() <= local.area() / 2.0).then(|| [r.x0, r.y0, r.x1, r.y1].map(|v| v as u32))
    }

    pub(super) fn draw_pdf_image<'a>(
        &mut self,
        image: hayro_interpret::Image<'a, '_>,
        props: ImageDrawProps<'a>,
        full_charge: bool,
    ) {
        let local = Rect::new(0.0, 0.0, image.width() as f64, image.height() as f64);
        let (x, y) = x_y_advances(&props.transform);
        let extent_w = reduce::extent(image.width(), x.length());
        let extent_h = reduce::extent(image.height(), y.length());
        let target_width = extent_w.ceil() as u32;
        let target_height = extent_h.ceil() as u32;
        // A recording that can't keep the decoded image gives up before decoding it (a map's
        // 24765x29060 stencil is 720 MB, more than a list is kept to).
        let channels = if matches!(image, hayro_interpret::Image::Stencil(_)) { 1 } else { 4 };
        let bytes = image.width().min(target_width) as usize * image.height().min(target_height) as usize * channels;
        if self.ctx.cannot_hold(bytes) {
            return;
        }
        // Keep decoder hints and the decoded-image cache keyed to the original placement;
        // snap the drawing transform onto whole device pixels for raster images and reduced
        // stencils (enlarged 1-bit stencils such as small inline glyphs keep their exact grid
        // so outward snapping cannot widen thin strokes).
        let fit = !self.in_type3_glyph
            && (!matches!(image, hayro_interpret::Image::Stencil(_))
                || extent_w < f64::from(image.width())
                || extent_h < f64::from(image.height()));
        let mut transform = if fit {
            reduce::gridfit(props.transform, image.width(), image.height())
        } else {
            props.transform
        };

        self.apply_image_props(&props);
        self.ctx.set_paint_transform(Affine::IDENTITY);
        self.ctx.set_aliasing_threshold(Some(1));
        // Decoded, resized, or grid-fitted for this scale's pixels: a list keeps its scale
        // so zooming in never stretches a baked snap or skips grid-fitting on a later fractional zoom.
        let [a, b, c, d, ..] = props.transform.as_coeffs();
        let rectilinear = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        if self.ctx.recording()
            && (image.width() > target_width || image.height() > target_height || (fit && rectilinear))
        {
            self.ctx.scale_bound();
        }

        let mut decoded = false;
        match image {
            hayro_interpret::Image::Stencil(s) => {
                // A colour stencil decodes only what this target shows: a tile of a zoomed-in
                // map needs a few hundred of its 24765x29060 pixels, not all of them.
                let window = matches!(s.paint(), Paint::Color(_)).then(|| self.visible_window(transform, local)).flatten();
                s.with_stencil_window(
                    |stencil, paint, origin| {
                        decoded = true;
                        transform *= Affine::translate((origin.0 as f64, origin.1 as f64))
                            * Affine::scale_non_uniform(stencil.scale_factors.0 as f64, stencil.scale_factors.1 as f64);

                        match paint {
                            Paint::Color(c) => {
                                let color = if self.shape != 0 {
                                    [0, 0, 0, 255]
                                } else {
                                    self.theme.ink(c.to_rgba().to_rgba8(), false)
                                };
                                let alpha = color[3];

                                let blend_mode = self.ctx.blend_mode();
                                let push_layer =
                                    alpha != 255 || blend_mode != peniko::BlendMode::default();
                                self.ctx.set_transform(transform);
                                if push_layer {
                                    self.ctx.push_layer(
                                        None,
                                        Some(blend_mode),
                                        Some(alpha as f32 / 255.0),
                                        None,
                                        None,
                                    );
                                }
                                let old_rule = *self.ctx.fill_rule();
                                self.ctx.set_fill_rule(Fill::NonZero);

                                self.draw_image(
                                    RenderImageData::Solid(SolidColorImage {
                                        color: [color[0], color[1], color[2]],
                                        width: stencil.width,
                                        height: stencil.height,
                                        interpolate: stencil.interpolate,
                                    }),
                                    Some(stencil),
                                );

                                if push_layer {
                                    self.ctx.pop_layer();
                                }

                                self.ctx.set_fill_rule(old_rule);
                            }
                            // A small stencil drawn without interpolation covers exactly its set
                            // pixels: fill their outline with the pattern, rather than drawing a
                            // canvas-sized mask for it (a page can hold thousands of them).
                            Paint::Pattern(_)
                                if !stencil.interpolate
                                    && stencil.scale_factors == (1.0, 1.0)
                                    && u64::from(stencil.width) * u64::from(stencil.height)
                                        <= SMALL_STENCIL =>
                            {
                                let stencil_rect =
                                    Rect::new(0.0, 0.0, stencil.width as f64, stencil.height as f64);
                                let blend_mode = self.ctx.blend_mode();
                                let push_layer = blend_mode != peniko::BlendMode::default();
                                self.ctx.set_transform(transform);
                                if push_layer {
                                    self.ctx.push_layer(None, Some(blend_mode), None, None, None);
                                }
                                let clip_path = self.set_paint(paint, || stencil_rect, None);
                                if let Some(clip_path) = clip_path.as_ref() {
                                    self.push_clip_path_inner(clip_path, FillRule::NonZero);
                                }
                                let old_rule = *self.ctx.fill_rule();
                                self.ctx.set_fill_rule(Fill::NonZero);
                                self.ctx.fill_path(&set_pixels(&stencil));
                                self.ctx.set_fill_rule(old_rule);
                                if clip_path.is_some() {
                                    self.ctx.pop_clip();
                                }
                                if push_layer {
                                    self.ctx.pop_layer();
                                }
                            }
                            Paint::Pattern(_) if self.ctx.recording() => {
                                self.ctx.unsupported("pattern stencil");
                            }
                            Paint::Pattern(_) => {
                                let (width, height) = (self.ctx.width(), self.ctx.height());
                                let stencil_rect = Rect::new(
                                    0.0,
                                    0.0,
                                    stencil.width as f64,
                                    stencil.height as f64,
                                );
                                let mask_pix = {
                                    let rgb_bytes = ImageData::Rgb(RgbData {
                                        data: vec![
                                            255;
                                            stencil.width as usize
                                                * stencil.height as usize
                                                * 3
                                        ],
                                        width: stencil.width,
                                        height: stencil.height,
                                        interpolate: stencil.interpolate,
                                        scale_factors: stencil.scale_factors,
                                    });
                                    let mut ctx = self.child_context(width, height);
                                    let mut sub_renderer = Renderer::new(&mut ctx, self.global);
                                    let mut sub_pix = Pixmap::new(width, height);
                                    sub_renderer.ctx.set_transform(transform);
                                    sub_renderer.draw_image(rgb_bytes, Some(stencil));
                                    sub_renderer.ctx.flush();
                                    let mut resources = vello_cpu::Resources::default();
                                    sub_renderer.ctx.render_to(&mut sub_pix, &mut resources);
                                    sub_pix
                                };

                                self.ctx.push_layer(
                                    None,
                                    Some(self.ctx.blend_mode()),
                                    None,
                                    Some(Mask::new_luminance(&mask_pix)),
                                    None,
                                );
                                self.ctx.set_transform(transform);

                                let clip_path = self.set_paint(paint, || stencil_rect, None);
                                if let Some(clip_path) = clip_path.as_ref() {
                                    self.push_clip_path_inner(clip_path, FillRule::NonZero);
                                }
                                self.ctx.fill_rect(&stencil_rect);
                                if clip_path.is_some() {
                                    self.ctx.pop_clip();
                                }

                                self.ctx.pop_layer();
                            }
                        };
                    },
                    Some((target_width, target_height)),
                    window,
                );
            }
            // Stream reductions that wouldn't fit the decoded image cache. Night mode
            // classifies the whole source before changing its colours.
            hayro_interpret::Image::Raster(ref r)
                if full_charge && !self.in_type3_glyph && self.theme == crate::PageTheme::Original
                && u64::from(r.width()) * u64::from(r.height()) > (DECODED_IMAGES_BYTES.min(hayro_interpret::hayro_syntax::max_decoded_len()) / 3) as u64
                && let Some((pixmap, at, bounds)) = reduce::streamed(r, transform, self.global.level, &self.global.guard) =>
            {
                decoded = true;
                self.ctx.scale_bound();
                self.draw_pixmap(Arc::new(pixmap), ImageQuality::Low, at, bounds);
            }
            hayro_interpret::Image::Raster(r) => {
                let key = r.reusable().then(|| (r.cache_key(), target_width, target_height));
                let kept = key.and_then(|k| self.decoded_images.images.get(&k).cloned());
                let hit = matches!(kept, Some(Some(_)));
                let room = DECODED_IMAGES_BYTES - self.decoded_images.bytes;
                let mut keep = None;
                let mut draw =
                    |mut image: ImageData, mut alpha: Option<LumaData>| {
                        decoded = true;
                        let night = self.theme == crate::PageTheme::Night && {
                            // Scanners can split one page into full-width or full-height bands.
                            // Compare with the whole crop, not with the tile being rendered.
                            let area = props.transform.determinant().abs() * local.width() * local.height();
                            let bounds = props.transform.transform_rect_bbox(local);
                            let (w, h) = self.page_extent;
                            let paper_sized = area >= self.page_area * 0.35 || bounds.width() >= w * 0.90 || bounds.height() >= h * 0.90;
                            super::night::adapt(&mut image, alpha.as_ref(), paper_sized, self.in_type3_glyph)
                        };
                        // An image and its mask are one picture, and a soft mask often holds the
                        // shapes (labels, outlines): enlarging the colours smoothly and the mask
                        // with nearest-neighbour drew some mask rows twice, so 4 pt bars of a
                        // 60x40 picture at 1.25x came out 3.25 to 5.25 pt (#660). So an image
                        // with /Interpolate smooths its mask too, whether the mask leaves the
                        // flag out or says false (as image tools write it, /Matte or not:
                        // un-premultiplying needs both filtered alike).
                        if let Some(alpha) = alpha.as_mut() {
                            alpha.interpolate |= image.interpolate();
                        }
                        let (sx, sy) = image.scale_factors();
                        transform *= Affine::scale_non_uniform(sx as f64, sy as f64);
                        if !self.in_type3_glyph && self.draw_on_grid(&mut image, &mut alpha, transform, night) {
                            return;
                        }
                        self.ctx.set_transform(transform);
                        let source = match image {
                            ImageData::Luma(gray) => RenderImageData::Luma(gray, night),
                            ImageData::Rgb(rgb) => RenderImageData::Rgb(rgb),
                        };
                        self.draw_image(source, alpha);
                    };
                match kept {
                    Some(Some((image, alpha))) => draw(image, alpha),
                    seen => r.with_rgba(
                        |image, alpha| {
                            if seen.is_some() && decoded_bytes(&image, alpha.as_ref()) <= room {
                                keep = Some((image.clone(), alpha.clone()));
                            }
                            draw(image, alpha);
                        },
                        Some((target_width, target_height)),
                    ),
                }
                if let Some(key) = key
                    && !hit
                {
                    if let Some((image, alpha)) = &keep {
                        self.decoded_images.bytes += decoded_bytes(image, alpha.as_ref());
                    }
                    self.decoded_images.images.insert(key, keep);
                }
            }
        }

        // The decoder can decline a reduced allocation without invoking
        // its callback. That's a budget stop, not a successful blank image.
        if !full_charge && !decoded {
            self.global.guard.stop();
        }
        self.ctx
            .set_aliasing_threshold(self.global.aliasing_threshold);
    }
}

trait Splat4thExt {
    fn splat_4th(self) -> Self;
}

impl<S: Simd> Splat4thExt for u8x32<S> {
    #[inline(always)]
    fn splat_4th(self) -> Self {
        [
            self[3], self[3], self[3], self[3], self[7], self[7], self[7], self[7], self[11],
            self[11], self[11], self[11], self[15], self[15], self[15], self[15], self[19],
            self[19], self[19], self[19], self[23], self[23], self[23], self[23], self[27],
            self[27], self[27], self[27], self[31], self[31], self[31], self[31],
        ]
        .simd_into(self.simd)
    }
}

fn resize_image_data(
    scaler: &Scaler,
    data: Vec<u8>,
    src_width: u32,
    src_height: u32,
    new_width: u32,
    new_height: u32,
    pixel_format: ImagePixelFormat,
) -> Vec<u8> {
    match pixel_format {
        ImagePixelFormat::Luma => resize_image_data_impl::<1>(
            scaler,
            data,
            src_width,
            src_height,
            new_width,
            new_height,
            |scaler, source_size, target_size| {
                scaler.plan_planar_resampling(source_size, target_size)
            },
        ),
        ImagePixelFormat::Rgb => resize_image_data_impl::<3>(
            scaler,
            data,
            src_width,
            src_height,
            new_width,
            new_height,
            |scaler, source_size, target_size| scaler.plan_rgb_resampling(source_size, target_size),
        ),
        ImagePixelFormat::PremultipliedRgba => resize_image_data_impl::<4>(
            scaler,
            data,
            src_width,
            src_height,
            new_width,
            new_height,
            |scaler, source_size, target_size| {
                scaler.plan_rgba_resampling(source_size, target_size, false)
            },
        ),
    }
}

fn resize_image_data_impl<const N: usize>(
    scaler: &Scaler,
    data: Vec<u8>,
    src_width: u32,
    src_height: u32,
    new_width: u32,
    new_height: u32,
    plan: impl FnOnce(&Scaler, ImageSize, ImageSize) -> Result<Arc<Resampling<u8, N>>, PicScaleError>,
) -> Vec<u8> {
    let source_size = ImageSize::new(src_width as usize, src_height as usize);
    let target_size = ImageSize::new(new_width as usize, new_height as usize);
    let src =
        ImageStore::<u8, N>::from_slice(&data, src_width as usize, src_height as usize).unwrap();
    let mut out = vec![0; new_width as usize * new_height as usize * N];
    let mut dst =
        ImageStoreMut::<u8, N>::from_slice(&mut out, new_width as usize, new_height as usize)
            .unwrap();
    let plan = plan(scaler, source_size, target_size).unwrap();
    plan.resample(&src, &mut dst).unwrap();
    out
}

fn downscale_with_alpha<const N: usize>(
    level: Level,
    scaler: &Scaler,
    mut color: Vec<u8>,
    alpha: Vec<u8>,
    src_width: u32,
    src_height: u32,
    new_width: u32,
    new_height: u32,
) -> Vec<u8> {
    premultiply_with_alpha::<N>(level, &mut color, &alpha);

    let color_format = if N == 1 {
        ImagePixelFormat::Luma
    } else {
        ImagePixelFormat::Rgb
    };
    let color = resize_image_data(
        scaler,
        color,
        src_width,
        src_height,
        new_width,
        new_height,
        color_format,
    );
    let alpha = resize_image_data(
        scaler,
        alpha,
        src_width,
        src_height,
        new_width,
        new_height,
        ImagePixelFormat::Luma,
    );

    color
        .as_chunks::<N>()
        .0
        .iter()
        .zip(alpha)
        .flat_map(|(pixel, a)| match pixel.as_slice() {
            [g] => [*g, *g, *g, a],
            [r, g, b] => [*r, *g, *b, a],
            _ => unreachable!(),
        })
        .collect()
}

pub(super) fn premultiply_with_alpha<const N: usize>(level: Level, color: &mut [u8], alpha: &[u8]) {
    let simd_pixels = alpha.len() / 32 * 32;
    let (simd_color, tail_color) = color.split_at_mut(simd_pixels * N);
    let (simd_alpha, tail_alpha) = alpha.split_at(simd_pixels);

    #[inline(always)]
    fn premultiply_luma_simd<S: Simd>(simd: S, luma: &mut [u8], alpha: &[u8]) {
        for (luma, alpha) in luma
            .as_chunks_mut::<32>()
            .0
            .iter_mut()
            .zip(alpha.as_chunks::<32>().0)
        {
            let premultiplied = normalized_mul(
                simd,
                u8x32::from_slice(simd, luma),
                u8x32::from_slice(simd, alpha),
            );
            premultiplied.store_slice(luma);
        }
    }

    #[inline(always)]
    fn premultiply_rgb_simd<S: Simd>(simd: S, rgb: &mut [u8], alpha: &[u8]) {
        const ALPHA_INDICES: [[u8; 16]; 3] = [
            [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5],
            [5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10],
            [
                10, 11, 11, 11, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15,
            ],
        ];

        let [i0, i1, i2] = ALPHA_INDICES;
        let (i0, i1, i2) = (i0.simd_into(simd), i1.simd_into(simd), i2.simd_into(simd));

        for (rgb, alpha) in rgb
            .as_chunks_mut::<96>()
            .0
            .iter_mut()
            .zip(alpha.as_chunks::<32>().0)
        {
            let (low, high) = simd.split_u8x32(u8x32::from_slice(simd, alpha));
            let alphas = [
                simd.combine_u8x16(
                    simd.swizzle_dyn_u8x16(low, i0),
                    simd.swizzle_dyn_u8x16(low, i1),
                ),
                simd.combine_u8x16(
                    simd.swizzle_dyn_u8x16(low, i2),
                    simd.swizzle_dyn_u8x16(high, i0),
                ),
                simd.combine_u8x16(
                    simd.swizzle_dyn_u8x16(high, i1),
                    simd.swizzle_dyn_u8x16(high, i2),
                ),
            ];

            for (rgb, alpha) in rgb.as_chunks_mut::<32>().0.iter_mut().zip(alphas) {
                normalized_mul(simd, u8x32::from_slice(simd, rgb), alpha).store_slice(rgb);
            }
        }
    }

    if N == 1 {
        fearless_simd::dispatch!(level, simd => premultiply_luma_simd(simd, simd_color, simd_alpha));
    } else {
        fearless_simd::dispatch!(level, simd => premultiply_rgb_simd(simd, simd_color, simd_alpha));
    }

    for (pixel, a) in tail_color.as_chunks_mut::<N>().0.iter_mut().zip(tail_alpha) {
        for c in pixel {
            *c = div_255(u16::from(*c) * u16::from(*a)) as u8;
        }
    }
}

fn premultiply_rgba(level: Level, data: &mut [u8]) {
    let simd_len = data.len() / 32 * 32;
    let (simd_data, tail) = data.split_at_mut(simd_len);

    #[inline(always)]
    fn premultiply_rgba_simd<S: Simd>(simd: S, data: &mut [u8]) {
        let alpha_lanes: mask8x32<S> = [
            0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0,
            -1, 0, 0, 0, -1,
        ]
        .simd_into(simd);
        for chunk in data.as_chunks_mut::<32>().0 {
            let rgba = u8x32::from_slice(simd, chunk);
            let premultiplied = normalized_mul(simd, rgba, rgba.splat_4th());
            alpha_lanes.select(rgba, premultiplied).store_slice(chunk);
        }
    }

    fearless_simd::dispatch!(level, simd => premultiply_rgba_simd(simd, simd_data));

    for pixel in tail.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        pixel[0] = div_255(u16::from(pixel[0]) * alpha) as u8;
        pixel[1] = div_255(u16::from(pixel[1]) * alpha) as u8;
        pixel[2] = div_255(u16::from(pixel[2]) * alpha) as u8;
    }
}

#[inline(always)]
fn normalized_mul<S: Simd>(simd: S, a: u8x32<S>, b: u8x32<S>) -> u8x32<S> {
    let (a_low, a_high) = simd.widen_u8x32(a);
    let (b_low, b_high) = simd.widen_u8x32(b);
    simd.narrow_u16x16((a_low * b_low).div_255(), (a_high * b_high).div_255())
}

trait Div255Ext {
    fn div_255(self) -> Self;
}

impl<S: Simd> Div255Ext for u16x16<S> {
    #[inline(always)]
    fn div_255(self) -> Self {
        (self + Self::splat(self.simd, 255)) >> 8
    }
}

#[inline(always)]
const fn div_255(value: u16) -> u16 {
    (value + 255) >> 8
}

/// Stencils of at most this many pixels painted with a pattern are filled as paths.
const SMALL_STENCIL: u64 = 1 << 16;

/// The outline of a stencil's set pixels: a rectangle per run of them in each row, in the
/// stencil's pixel space.
fn set_pixels(stencil: &LumaData) -> BezPath {
    let mut path = BezPath::new();
    let w = stencil.width as usize;
    for (y, row) in stencil.data.chunks_exact(w.max(1)).enumerate() {
        let mut x = 0;
        while x < w {
            if row[x] < 128 {
                x += 1;
                continue;
            }
            let start = x;
            while x < w && row[x] >= 128 {
                x += 1;
            }
            let (x0, x1, y0, y1) = (start as f64, x as f64, y as f64, y as f64 + 1.0);
            path.move_to((x0, y0));
            path.line_to((x1, y0));
            path.line_to((x1, y1));
            path.line_to((x0, y1));
            path.close_path();
        }
    }
    path
}
