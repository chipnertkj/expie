//! Settings of areas that respond to the mouse.

use expie_elab::{EffectDialect, Host, PassCx, StableId};
use expie_input::{
    event::{Event, Handler},
    term::{Area, AreaPart},
};

use crate::{
    MouseBinding,
    binding::BindingKind,
    event::{
        MouseButton, MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease, MouseWheel,
    },
};

/// Adds mouse events to [`Area`].
pub trait MouseArea<R, F, S, P> {
    /// Emit `effect` for each [`MousePress`] of the main button on this area.
    #[must_use = "builder"]
    fn on_mouse_press<E>(self, effect: E) -> Area<R, F, S, (P, OnMousePress<E>)>
    where
        E: Clone + 'static;

    /// Turn each [`MousePress`] of a `button` on this area into an effect.
    #[must_use = "builder"]
    fn on_mouse_press_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMousePressWith<G>)>
    where
        G: Fn(&MousePress) -> E + 'static;

    /// Emit `effect` for each [`MouseRelease`] of the main button, after it was
    /// pressed on this area.
    #[must_use = "builder"]
    fn on_mouse_release<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseRelease<E>)>
    where
        E: Clone + 'static;

    /// Turn each [`MouseRelease`] of a `button` into an effect, after it was
    /// pressed on this area.
    #[must_use = "builder"]
    fn on_mouse_release_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseReleaseWith<G>)>
    where
        G: Fn(&MouseRelease) -> E + 'static;

    /// Emit `effect` for each [`MouseClick`] of the main button on this area.
    ///
    /// Use [`Area::on`] if the effect depends on the event, such as on its
    /// modifier keys.
    #[must_use = "builder"]
    fn on_mouse_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseClick<E>)>
    where
        E: Clone + 'static;

    /// Turn each [`MouseClick`] of a `button` on this area into an effect.
    ///
    /// Clicks of buttons that the area does not handle are sent to the area
    /// around it.
    ///
    /// # Examples
    ///
    /// ```
    /// use expie_input::term_prelude::*;
    /// use expie_mouse::term_prelude::*;
    ///
    /// let strip = area(()).on_mouse_click_with(MouseButton::Secondary, |click| click.position);
    /// ```
    #[must_use = "builder"]
    fn on_mouse_click_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseClickWith<G>)>
    where
        G: Fn(&MouseClick) -> E + 'static;

    /// Emit `effect` for each [`MouseDoubleClick`] of the main button on this
    /// area.
    #[must_use = "builder"]
    fn on_mouse_double_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseDoubleClick<E>)>
    where
        E: Clone + 'static;

    /// Turn each [`MouseDoubleClick`] of a `button` on this area into an
    /// effect.
    #[must_use = "builder"]
    fn on_mouse_double_click_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseDoubleClickWith<G>)>
    where
        G: Fn(&MouseDoubleClick) -> E + 'static;

    /// Turn each [`MouseDrag`] that starts on this area into an effect.
    ///
    /// Only handles the main button.
    #[must_use = "builder"]
    fn on_mouse_drag<E, G>(self, handler: G) -> Area<R, F, S, (P, OnMouseDragWith<G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static;

    /// Turn each [`MouseDrag`] that starts on this area with a `button` into an
    /// effect.
    #[must_use = "builder"]
    fn on_mouse_drag_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseDragWith<G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static;

    /// Turn each [`MouseWheel`] event on this area into an effect.
    #[must_use = "builder"]
    fn on_mouse_wheel<E, G>(self, handler: G) -> Area<R, F, S, (P, OnMouseWheel<G>)>
    where
        G: Fn(&MouseWheel) -> E + 'static;
}

impl<R, F, S, P> MouseArea<R, F, S, P> for Area<R, F, S, P> {
    fn on_mouse_press<E>(self, effect: E) -> Area<R, F, S, (P, OnMousePress<E>)>
    where
        E: Clone + 'static,
    {
        self.with(OnMousePress { effect })
    }

    fn on_mouse_press_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMousePressWith<G>)>
    where
        G: Fn(&MousePress) -> E + 'static,
    {
        self.with(OnMousePressWith {
            button,
            call: handler,
        })
    }

    fn on_mouse_release<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseRelease<E>)>
    where
        E: Clone + 'static,
    {
        self.with(OnMouseRelease { effect })
    }

    fn on_mouse_release_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseReleaseWith<G>)>
    where
        G: Fn(&MouseRelease) -> E + 'static,
    {
        self.with(OnMouseReleaseWith {
            button,
            call: handler,
        })
    }

    fn on_mouse_double_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseDoubleClick<E>)>
    where
        E: Clone + 'static,
    {
        self.with(OnMouseDoubleClick { effect })
    }

    fn on_mouse_double_click_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseDoubleClickWith<G>)>
    where
        G: Fn(&MouseDoubleClick) -> E + 'static,
    {
        self.with(OnMouseDoubleClickWith {
            button,
            call: handler,
        })
    }

    fn on_mouse_wheel<E, G>(self, handler: G) -> Area<R, F, S, (P, OnMouseWheel<G>)>
    where
        G: Fn(&MouseWheel) -> E + 'static,
    {
        self.with(OnMouseWheel { call: handler })
    }

    fn on_mouse_click<E>(self, effect: E) -> Area<R, F, S, (P, OnMouseClick<E>)>
    where
        E: Clone + 'static,
    {
        self.with(OnMouseClick { effect })
    }

    fn on_mouse_drag<E, G>(self, handler: G) -> Area<R, F, S, (P, OnMouseDragWith<G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static,
    {
        self.on_mouse_drag_with(MouseButton::Main, handler)
    }

    fn on_mouse_click_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseClickWith<G>)>
    where
        G: Fn(&MouseClick) -> E + 'static,
    {
        self.with(OnMouseClickWith {
            button,
            call: handler,
        })
    }

    fn on_mouse_drag_with<E, G>(
        self,
        button: MouseButton,
        handler: G,
    ) -> Area<R, F, S, (P, OnMouseDragWith<G>)>
    where
        G: Fn(&MouseDrag) -> E + 'static,
    {
        self.with(OnMouseDragWith {
            button,
            call: handler,
        })
    }
}

/// Define an [`AreaPart`] that handles an event of a chosen button.
macro_rules! button_part {
    ($(#[$doc:meta])* $name:ident, $event:ty, $binding:ident) => {
        $(#[$doc])*
        #[derive(derive_more::Debug, Clone, Copy)]
        pub struct $name<F> {
            /// The button to handle.
            button: MouseButton,
            /// The function to call with the event.
            #[debug(skip)]
            call: F,
        }

        impl<'id, H, D, E, F> AreaPart<'id, H, D, E> for $name<F>
        where
            D: EffectDialect<Binding<E>: From<MouseBinding<E>>>,
            E: 'static,
            F: Fn(&$event) -> E + 'static,
        {
            fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
            where
                H: Host,
            {
                let Self { button, call } = self;
                let handler = Handler::new(area, call);
                let binding = MouseBinding::from(BindingKind::$binding { button, handler });
                cx.push_effect(binding.into());
            }
        }
    };
}

button_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_press_with`].
    OnMousePressWith, MousePress, Press
}
button_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_release_with`].
    OnMouseReleaseWith, MouseRelease, Release
}
button_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_click_with`].
    OnMouseClickWith, MouseClick, Click
}
button_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_double_click_with`].
    OnMouseDoubleClickWith, MouseDoubleClick, DoubleClick
}
button_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_drag_with`].
    OnMouseDragWith, MouseDrag, Drag
}

/// Define an [`AreaPart`] that emits the same effect for each event of the main
/// button.
macro_rules! effect_part {
    ($(#[$doc:meta])* $name:ident, $event:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy)]
        pub struct $name<E> {
            /// The effect to emit.
            effect: E,
        }

        impl<'id, H, D, E> AreaPart<'id, H, D, E> for $name<E>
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
                cx.push_effect(<$event>::bind(handler).into());
            }
        }
    };
}

effect_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_press`].
    OnMousePress, MousePress
}
effect_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_release`].
    OnMouseRelease, MouseRelease
}
effect_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_click`].
    OnMouseClick, MouseClick
}
effect_part! {
    /// [`AreaPart`] created by [`MouseArea::on_mouse_double_click`].
    OnMouseDoubleClick, MouseDoubleClick
}

/// [`AreaPart`] created by [`MouseArea::on_mouse_wheel`].
#[derive(derive_more::Debug, Clone, Copy)]
pub struct OnMouseWheel<F> {
    /// The function to call with the event.
    #[debug(skip)]
    call: F,
}

impl<'id, H, D, E, F> AreaPart<'id, H, D, E> for OnMouseWheel<F>
where
    D: EffectDialect<Binding<E>: From<MouseBinding<E>>>,
    E: 'static,
    F: Fn(&MouseWheel) -> E + 'static,
{
    fn attach(self, area: StableId, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
    {
        let Self { call } = self;
        cx.push_effect(MouseWheel::bind(Handler::new(area, call)).into());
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
        let binding = MouseBinding::from(BindingKind::DragThreshold { area, distance });
        cx.push_effect(binding.into());
    }
}
