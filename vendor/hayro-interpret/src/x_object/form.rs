use super::xobject_oc;
use crate::CacheKey;
use crate::context::Context;
use crate::device::Device;
use crate::util::hash128;
use crate::{ClipPath, FillRule, interpret};
use hayro_syntax::content::TypedIter;
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::Dict;
use hayro_syntax::object::Stream;
use hayro_syntax::object::dict::keys::*;
use hayro_syntax::page::Resources;
use kurbo::{Affine, Rect, Shape};
use rustc_hash::FxHashMap;
use std::borrow::Cow;

pub(crate) struct FormXObject<'a> {
    pub(crate) decoded: Cow<'a, [u8]>,
    pub(crate) matrix: Affine,
    pub(crate) bbox: [f32; 4],
    is_transparency_group: bool,
    isolated: bool,
    knockout: bool,
    pub(crate) dict: Dict<'a>,
    pub(crate) resources: Option<Resources<'a>>,
}

impl<'a> FormXObject<'a> {
    pub(crate) fn new(stream: &Stream<'a>) -> Option<Self> {
        let dict = stream.dict();

        let decoded = stream.decoded_data().ok()?;
        let resources = dict.get(RESOURCES).map(Resources::new);

        let matrix = Affine::new(
            dict.get::<[f64; 6]>(MATRIX)
                .unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        );
        let bbox = dict.get::<[f32; 4]>(BBOX)?;
        let group = dict.get::<Dict<'_>>(GROUP);
        let is_transparency_group = group.is_some();
        let flag = |key| {
            group
                .as_ref()
                .and_then(|g| g.get::<bool>(key))
                .unwrap_or(false)
        };
        let (isolated, knockout) = (flag(I), flag(K));

        Some(Self {
            decoded,
            matrix,
            is_transparency_group,
            isolated,
            knockout,
            bbox,
            dict: dict.clone(),
            resources,
        })
    }

    pub(crate) fn draw(
        &self,
        resources: &Resources<'a>,
        context: &mut Context<'a>,
        device: &mut impl Device<'a>,
    ) {
        if !context.ocg_state.is_visible() {
            return;
        }

        if !context.begin_nested_interpretation() {
            return;
        }

        // The form's own `/OC` frame and anything its stream leaves open end with it, so a
        // stray `EMC` can't pop the caller's frame.
        let ocg_scope = context.ocg_state.push_scope();

        let has_oc = xobject_oc(&self.dict, context);
        if has_oc && !context.ocg_state.is_visible() {
            context.ocg_state.pop_scope(ocg_scope);
            context.end_nested_interpretation();
            return;
        }

        // A group in a knockout group is one element: its shape clears the group first.
        if self.is_transparency_group && device.knocks_out() {
            let shape_scope = context.ocg_state.push_scope();
            device.push_knockout_shape();
            self.draw_content(resources, context, device);
            device.pop_knockout_shape();
            context.ocg_state.pop_scope(shape_scope);
        }
        self.draw_content(resources, context, device);

        context.ocg_state.pop_scope(ocg_scope);
        context.end_nested_interpretation();
    }

    fn draw_content(
        &self,
        resources: &Resources<'a>,
        context: &mut Context<'a>,
        device: &mut impl Device<'a>,
    ) {
        let iter = TypedIter::new(self.decoded.as_ref());

        context.path_mut().truncate(0);
        context.save_state();
        context.pre_concat_affine(self.matrix);
        context.push_root_transform();

        let [x0, y0, x1, y1] = self.bbox.map(f64::from);
        let bounds = Rect::new(x0, y0, x1, y1);
        if self.is_transparency_group {
            let mask = context
                .compositing_mut()
                .soft_mask
                .take()
                .map(|m| m.for_group(context.ctm().transform_rect_bbox(bounds)));
            device.push_group(
                context.fill_paint().alpha,
                mask,
                std::mem::take(&mut context.compositing_mut().blend_mode),
                self.isolated,
                self.knockout,
            );

            context.fill_paint_mut().alpha = 1.0;
            context.stroke_paint_mut().alpha = 1.0;
        }

        let handled = self.isolated
            && !self.knockout
            && self.dict.obj_id().is_some()
            && self.resources.as_ref().is_some_and(|resources| {
                device.draw_isolated(&IsolatedForm {
                    form: self,
                    context,
                    resources,
                    bounds,
                    transform: context.ctm(),
                })
            });
        if !handled {
            device.push_clip_path(&ClipPath {
                path: context.ctm() * bounds.to_path(0.1),
                fill: FillRule::NonZero,
            });
            interpret(
                iter,
                self.resources.as_ref().unwrap_or(resources),
                context,
                device,
            );
            device.pop_clip();
        }

        if self.is_transparency_group {
            device.pop_transparency_group();
        }

        context.pop_root_transform();
        context.restore_state(device);
    }
}

/// An indirect, self-contained transparency group after its external opacity,
/// blend and soft mask have been taken by the caller's transparency layer.
pub struct IsolatedForm<'b, 'a> {
    form: &'b FormXObject<'a>,
    resources: &'b Resources<'a>,
    context: &'b Context<'a>,
    /// The form-space clip.
    pub bounds: Rect,
    /// Form space to the enclosing device.
    pub transform: Affine,
}

impl<'a> IsolatedForm<'_, 'a> {
    /// Identity of the source and inherited state, excluding the raster transform.
    /// Reject state that cannot be compared without keeping interpreter objects alive.
    pub fn source_key(&self) -> Option<u128> {
        let ctx = self.context;
        let text = ctx.text_state();
        if text.font.is_some()
            || text.font_dict.is_some()
            || text.clip_shown
            || !text.clip_paths.is_empty()
            || ctx.compositing().transfer_function.is_some()
        {
            return None;
        }
        let mut colors = Vec::new();
        for paint in [ctx.fill_paint(), ctx.stroke_paint()] {
            if paint.pattern.is_some() {
                return None;
            }
            colors.push((
                paint.color_space.device_kind()?,
                paint.color.iter().map(|c| c.to_bits()).collect::<Vec<_>>(),
            ));
        }
        let stroke = ctx.stroke_props();
        Some(hash128(&(
            self.form.dict.obj_id()?,
            ctx.nesting_depth(),
            ctx.settings
                .ocg_visibility
                .as_ref()
                .map(|v| v.fingerprint()),
            colors,
            (
                stroke.line_width.to_bits(),
                stroke.line_cap as u8,
                stroke.line_join as u8,
                stroke.miter_limit.to_bits(),
                stroke.dash_offset.to_bits(),
                stroke
                    .dash_array
                    .iter()
                    .map(|c| c.to_bits())
                    .collect::<Vec<_>>(),
            ),
            (
                text.char_space.to_bits(),
                text.word_space.to_bits(),
                text.horizontal_scaling.to_bits(),
                text.leading.to_bits(),
                text.font_size.to_bits(),
                text.rise.to_bits(),
                text.render_mode as u8,
                text.text_matrix.cache_key(),
                text.text_line_matrix.cache_key(),
            ),
        )))
    }

    /// Evaluate the group on an independent transparent surface. The caller supplies
    /// the form-space clip when compositing, so antialiased edges aren't clipped twice.
    pub fn interpret(&self, device: &mut impl Device<'a>, transform: Affine, target: Rect) {
        let mut state = self.context.snapshot();
        state.ctm = transform;
        let mut ctx = Context::new_with(
            transform,
            target,
            &self.context.interpreter_cache,
            self.context.xref,
            self.context.settings.clone(),
            state,
            self.context.nesting_depth(),
        );
        interpret(
            TypedIter::new(self.form.decoded.as_ref()),
            self.resources,
            &mut ctx,
            device,
        );
    }

    /// Estimate calls and path work without expanding the form DAG. Only follow
    /// indirect forms with their own resources. This is a planning hint, never
    /// a replacement for charging actual draws (including cache hits).
    pub fn exceeds_work(&self, calls: u64, segments: u64, mut check: impl FnMut()) -> bool {
        type Work = (u64, u64);
        fn count(
            form: &FormXObject<'_>,
            depth: u32,
            limit: Work,
            seen: &mut FxHashMap<u128, Work>,
            check: &mut impl FnMut(),
        ) -> Work {
            let Some(resources) = &form.resources else {
                return (1, 0);
            };
            if depth >= crate::context::MAX_NESTED_INTERPRETATION_DEPTH {
                return (0, 0);
            }
            let mut iter = TypedIter::new(form.decoded.as_ref());
            let mut work: Work = (1, 0);
            while let Some(op) = iter.next() {
                use TypedInstruction::*;
                check();
                match op {
                    RectPath(_) => work.1 += 5,
                    MoveTo(_) | LineTo(_) | CubicTo(_) | CubicStartTo(_) | CubicEndTo(_)
                    | ClosePath(_) => work.1 += 1,
                    XObject(x) => {
                        let Some(stream) = resources.get_x_object(x.0) else {
                            continue;
                        };
                        let dict = stream.dict();
                        if dict.obj_id().is_none()
                            || !dict
                                .get::<hayro_syntax::object::Name<'_>>(SUBTYPE)
                                .is_some_and(|name| name.as_ref() == FORM)
                        {
                            continue;
                        }
                        let key = stream.cache_key();
                        let child = if let Some(&n) = seen.get(&key) {
                            n
                        } else {
                            // A back edge must not decode the entire active chain again.
                            seen.insert(key, (0, 0));
                            let n = FormXObject::new(&stream)
                                .map_or((0, 0), |f| count(&f, depth + 1, limit, seen, check));
                            seen.insert(key, n);
                            n
                        };
                        work.0 = work.0.saturating_add(child.0);
                        work.1 = work.1.saturating_add(child.1);
                    }
                    _ => {}
                }
                if work.0 > limit.0 || work.1 > limit.1 {
                    break;
                }
            }
            work
        }
        let mut seen = FxHashMap::default();
        if let Some(id) = self.form.dict.obj_id() {
            seen.insert(hash128(&id), (0, 0));
        }
        let work = count(
            self.form,
            self.context.nesting_depth(),
            (calls, segments),
            &mut seen,
            &mut check,
        );
        work.0 > calls || work.1 > segments
    }
}
