//! Settings of areas.

use expie_elab::{EffectDialect, Host, PassCx, StableId};

/// Setting of a single area, added using [`Area::with`].
///
/// Lets other crates give areas new settings. [`Self::attach`] runs in every
/// pass, right before the contents of the area are built.
///
/// # Examples
///
/// A crate for pens could let each area choose how it responds to pressure:
///
/// ```
/// use std::collections::HashMap;
///
/// use expie_elab::{EffectDialect, Host, PassCx, StableId};
/// use expie_input::term::AreaPart;
///
/// /// Exponent applied to the pressure of a pen.
/// struct PressureCurve(f32);
///
/// /// Pen part of the store of a host.
/// struct PenStore {
///     curves: HashMap<StableId, PressureCurve>,
/// }
///
/// impl<'id, H, D, E> AreaPart<'id, H, D, E> for PressureCurve
/// where
///     H: Host<Store<'id>: AsMut<PenStore>>,
///     D: EffectDialect,
/// {
///     fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>) {
///         cx.store_mut().as_mut().curves.insert(area, self);
///     }
/// }
/// ```
///
/// The curve is then set using `area(..).with(PressureCurve(2.))`.
///
/// [`Area::with`]: crate::term::Area::with
pub trait AreaPart<'id, H, D, E> {
    /// Apply this setting to `area`.
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect;
}

/// Settings of an area on which [`Area::with`] was not called.
///
/// [`Area::with`]: crate::term::Area::with
impl<'id, H, D, E> AreaPart<'id, H, D, E> for () {
    fn attach(self, _area: StableId, _cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
    }
}

/// Settings from several calls to [`Area::with`], applied in the same order.
///
/// [`Area::with`]: crate::term::Area::with
impl<'id, H, D, E, A, B> AreaPart<'id, H, D, E> for (A, B)
where
    A: AreaPart<'id, H, D, E>,
    B: AreaPart<'id, H, D, E>,
{
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        let (first, second) = self;
        first.attach(area, cx);
        second.attach(area, cx);
    }
}
