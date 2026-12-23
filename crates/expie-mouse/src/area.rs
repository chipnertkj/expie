//! Settings of areas that respond to the mouse.

use expie_elab::{EffectDialect, Host, PassCx, StableId};
use expie_input::{
    AreaPart, Event,
    event::{Handler, On},
    term::Area,
};

use crate::{MouseBinding, MouseClick, MouseDrag};

/// Adds mouse events to [`Area`].
pub trait MouseArea<R, F, S, P> {
    /// Emit `effect` for each [`MouseClick`] on this area.
    ///
    /// Use [`Area::on`] if the effect depends on the event, such as on its
    /// modifier keys.
    #[must_use = "builder"]
    fn on_mouse_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseClick<E>)>
    where
        E: Clone + 'static;

    /// Turn each [`MouseDrag`] that starts on this area into an effect.
    #[must_use = "builder"]
    fn on_mouse_drag<E, G>(self, handler: G) -> Area<R, F, S, (P, On<MouseDrag, G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static;
}

impl<R, F, S, P> MouseArea<R, F, S, P> for Area<R, F, S, P> {
    fn on_mouse_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseClick<E>)>
    where
        E: Clone + 'static,
    {
        self.with(OnMouseClick { effect })
    }

    fn on_mouse_drag<E, G>(self, handler: G) -> Area<R, F, S, (P, On<MouseDrag, G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static,
    {
        self.on(handler)
    }
}

/// [`AreaPart`] that emits the same effect for each click, created by
/// [`MouseArea::on_mouse_click`].
#[derive(Debug, Clone, Copy)]
pub struct OnMouseClick<E> {
    /// The effect to emit.
    effect: E,
}

impl<'id, H, D, E> AreaPart<'id, H, D, E> for OnMouseClick<E>
where
    D: EffectDialect<Binding<E>: From<MouseBinding<E>>>,
    E: Clone + 'static,
{
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
    {
        let Self { effect } = self;
        let handler = Handler::new(area, move |_| effect.clone());
        cx.push_effect(MouseClick::bind(handler).into());
    }
}

/// Changes [`MouseSettings::drag_threshold`] for a single area.
///
/// Applies to drags that are handled by the area.
///
/// # Examples
///
/// A fader can follow the mouse from the first pixel:
///
/// ```
/// use expie_input::term_prelude::*;
/// use expie_mouse::term_prelude::*;
///
/// let fader = area(())
///     .with(MouseDragThreshold(0.))
///     .on_mouse_drag(|drag| drag.delta.y);
/// ```
///
/// [`MouseSettings::drag_threshold`]: crate::MouseSettings::drag_threshold
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseDragThreshold(pub f64);

impl<'id, H, D, E> AreaPart<'id, H, D, E> for MouseDragThreshold
where
    D: EffectDialect<Binding<E>: From<MouseBinding<E>>>,
{
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
    {
        let Self(distance) = self;
        cx.push_effect(MouseBinding::DragThreshold { area, distance }.into());
    }
}
