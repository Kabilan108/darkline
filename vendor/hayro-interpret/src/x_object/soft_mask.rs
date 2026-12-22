use super::form::FormXObject;
use crate::color::{Color, ColorComponents, ColorSpace};
use crate::context::{Context, InterpreterCache};
use crate::device::Device;
use crate::function::{Function, TransferFunction};
use crate::interpret::state::State;
use crate::util::hash128;
use crate::{CacheKey, InterpreterSettings};
use hayro_syntax::object::Name;
use hayro_syntax::object::Stream;
use hayro_syntax::object::dict::keys::*;
use hayro_syntax::object::{Dict, Object};
use hayro_syntax::page::Resources;
use hayro_syntax::xref::XRef;
use kurbo::Affine;
use smallvec::smallvec;
use std::fmt::Debug;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::rc::Rc;

/// Type type of mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskType {
    /// A luminosity mask.
    Luminosity,
    /// An alpha mask.
    Alpha,
}

struct Repr<'a> {
    dict_key: u128,
    parent_resources_key: Option<u128>,
    group: FormXObject<'a>,
    mask_type: MaskType,
    parent_resources: Resources<'a>,
    root_transform: Affine,
    bbox: kurbo::Rect,
    interpreter_cache: InterpreterCache<'a>,
    transfer_function: Option<TransferFunction>,
    settings: InterpreterSettings,
    background: Color,
    xref: &'a XRef,
    nesting_depth: u32,
}

impl Hash for Repr<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.dict_key.hash(state);
        self.nesting_depth.hash(state);
        self.parent_resources_key.hash(state);
        self.root_transform.cache_key().hash(state);
        self.bbox.cache_key().hash(state);
        // The mask's contents are drawn with the layer state, so two states mustn't share one.
        self.settings
            .ocg_visibility
            .as_ref()
            .map(|visibility| visibility.fingerprint())
            .unwrap_or(0)
            .hash(state);
    }
}

/// A soft mask.
#[derive(Clone)]
pub struct SoftMask<'a>(Rc<Repr<'a>>, Option<kurbo::Rect>);

impl Hash for SoftMask<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
        self.1.map(|r| r.cache_key()).hash(state);
    }
}

impl Debug for SoftMask<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SoftMask({:032x})", self.0.dict_key)
    }
}

impl PartialEq for SoftMask<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cache_key() == other.cache_key()
    }
}

impl Eq for SoftMask<'_> {}

impl CacheKey for SoftMask<'_> {
    fn cache_key(&self) -> u128 {
        hash128(self)
    }
}

impl<'a> SoftMask<'a> {
    pub(crate) fn new(
        dict: &Dict<'a>,
        context: &Context<'a>,
        parent_resources: Resources<'a>,
    ) -> Option<Self> {
        let group_stream = dict.get::<Stream<'_>>(G)?;
        let group = FormXObject::new(&group_stream)?;
        let transfer_function = dict
            .get::<Object<'_>>(TR)
            .and_then(|o| Function::new(&o))
            .map(TransferFunction::new);
        let (mask_type, background) = match dict.get::<Name<'_>>(S)?.deref() {
            LUMINOSITY => {
                // Patched: a group without a usable /CS dropped the whole mask (its fades drew
                // solid). /CS is required there, but published files leave it out; it only says
                // how to read /BC, so take the space from /BC's component count instead.
                let bc = dict.get::<ColorComponents>(BC);
                let cs = group
                    .dict
                    .get::<Dict<'_>>(GROUP)
                    .and_then(|g| g.get::<Object<'_>>(CS))
                    .and_then(|cs| ColorSpace::new(cs, &context.interpreter_cache.object_cache))
                    .unwrap_or_else(|| match bc.as_ref().map(|c| c.len()) {
                        Some(3) => ColorSpace::device_rgb(),
                        Some(4) => ColorSpace::device_cmyk(),
                        _ => ColorSpace::device_gray(),
                    });
                let color = bc
                    .map(|c| Color::new(cs, c, 1.0))
                    .unwrap_or(Color::new(ColorSpace::device_gray(), smallvec![0.0], 1.0));

                (MaskType::Luminosity, color)
            }
            ALPHA => (
                MaskType::Alpha,
                // Background color attribute should only be used with luminosity masks.
                Color::new(ColorSpace::device_gray(), smallvec![0.0], 1.0),
            ),
            _ => return None,
        };
        let nesting_depth = context.nesting_depth() + 1;
        let parent_resources_key = group
            .resources
            .is_none()
            .then(|| parent_resources.cache_key());

        Some(Self(
            Rc::new(Repr {
                dict_key: dict.cache_key(),
                parent_resources_key,
                group,
                mask_type,
                root_transform: context.ctm(),
                transfer_function,
                bbox: context.bbox(),
                interpreter_cache: context.interpreter_cache.clone(),
                settings: context.settings.clone(),
                xref: context.xref,
                background,
                parent_resources,
                nesting_depth,
            }),
            None,
        ))
    }

    // A form's layer opens before its clip. Its mask cannot affect anything
    // outside the group, even when the mask's own BBox spans the whole page.
    pub(crate) fn for_group(mut self, bounds: kurbo::Rect) -> Self {
        self.1 = Some(bounds);
        self
    }

    /// Interpret the contents of the mask into the given device.
    pub fn interpret(&self, device: &mut impl Device<'a>) {
        self.interpret_in(device, self.0.bbox, Affine::IDENTITY);
    }

    /// Bounds of the mask group in device space, including the form matrix.
    pub fn bounds(&self) -> kurbo::Rect {
        let [x0, y0, x1, y1] = self.0.group.bbox.map(f64::from);
        let bounds = (self.0.root_transform * self.0.group.matrix)
            .transform_rect_bbox(kurbo::Rect::new(x0, y0, x1, y1));
        self.1.map_or(bounds, |group| bounds.intersect(group))
    }

    /// Draw a device-space window into a translated target.
    pub fn interpret_in(&self, device: &mut impl Device<'a>, bbox: kurbo::Rect, offset: Affine) {
        let root = offset * self.0.root_transform;
        let state = State::new(root);
        let mut ctx = Context::new_with(
            root,
            bbox,
            &self.0.interpreter_cache,
            self.0.xref,
            self.0.settings.clone(),
            state,
            self.0.nesting_depth,
        );
        self.0
            .group
            .draw(&self.0.parent_resources, &mut ctx, device);
    }

    /// Return the underlying mask type.
    pub fn mask_type(&self) -> MaskType {
        self.0.mask_type
    }

    /// The background color against which the mask should be composited.
    pub fn background_color(&self) -> Color {
        self.0.background.clone()
    }

    /// Return the transfer function that should be used for the mask.
    pub fn transfer_function(&self) -> Option<&TransferFunction> {
        self.0.transfer_function.as_ref()
    }
}
