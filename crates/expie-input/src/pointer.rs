//! Events of the pointer.

use expie_elab::EffectDialect;
use expie_paint::kurbo::{Point, Vec2};

use crate::{
    Event,
    event::{Handler, On},
    term::Area,
};

/// The main button was pressed and released within the same area.
///
/// Sent to the innermost area that contained the pointer both times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    /// Position of the pointer in the window, at the time of the release.
    pub position: Point,
}

/// Distance that the pointer has to move from where the main button was pressed
/// for the press to become a [`Drag`].
///
/// Keeps a slightly unsteady press a [`Click`].
pub const DRAG_THRESHOLD: f64 = 4.;

/// The pointer was moved while holding the main button.
///
/// Sent to the area that the button was pressed on, even after the pointer
/// leaves it. A press that was handled as a drag does not end in a [`Click`].
///
/// # Examples
///
/// A fader can add up [`Self::delta`] to follow the pointer:
///
/// ```
/// use expie_input::Drag;
///
/// /// Move a fader that is `height` pixels tall, with values from 0 to 1.
/// fn move_fader(value: f64, height: f64, drag: &Drag) -> f64 {
///     (value - drag.delta.y / height).clamp(0., 1.)
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    /// Position of the pointer when the button was pressed.
    pub start: Point,
    /// Current position of the pointer.
    pub position: Point,
    /// Movement since the previous event of the same drag, or since
    /// [`Self::start`] for the first one.
    pub delta: Vec2,
}

/// Handler of any event defined by this crate.
///
/// Apps that also use events from other crates should make this a variant of
/// their own [`EffectDialect::Binding`].
#[derive(Debug, derive_more::From)]
#[non_exhaustive]
pub enum InputBinding<E> {
    /// Handler of [`Click`].
    Click(Handler<Click, E>),
    /// Handler of [`Drag`].
    Drag(Handler<Drag, E>),
}

impl<E: 'static> InputBinding<E> {
    /// Change the type of effect using `map`.
    ///
    /// Used to implement [`EffectDialect::map_effect`].
    #[must_use = "conversion"]
    pub fn map<New: 'static>(self, map: impl Fn(E) -> New + 'static) -> InputBinding<New> {
        match self {
            Self::Click(handler) => handler.map(map).into(),
            Self::Drag(handler) => handler.map(map).into(),
        }
    }
}

/// [`EffectDialect`] for apps that only use events from this crate.
#[derive(Debug, Clone, Copy)]
pub struct InputDialect;

impl EffectDialect for InputDialect {
    type Binding<E> = InputBinding<E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        binding.map(map)
    }
}

impl Event for Click {
    type Binding<E: 'static> = InputBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        handler.into()
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match binding {
            InputBinding::Click(handler) => Some(handler),
            InputBinding::Drag(_) => None,
        }
    }
}

impl Event for Drag {
    type Binding<E: 'static> = InputBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        handler.into()
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match binding {
            InputBinding::Drag(handler) => Some(handler),
            InputBinding::Click(_) => None,
        }
    }
}

impl<R, F, S, P> Area<R, F, S, P> {
    /// Emit `effect` for each [`Click`] on this area.
    ///
    /// Use [`Self::on`] if the effect depends on where the click was.
    #[expect(
        clippy::type_complexity,
        reason = "closures cannot be named in an alias"
    )]
    #[must_use = "builder"]
    pub fn on_click<E: Clone + 'static>(
        self,
        effect: E,
    ) -> Area<R, F, S, (P, On<Click, impl Fn(&Click) -> E + 'static>)> {
        self.on(move |_: &Click| effect.clone())
    }

    /// Turn each [`Drag`] that starts on this area into an effect.
    #[must_use = "builder"]
    pub fn on_drag<E, G>(self, handler: G) -> Area<R, F, S, (P, On<Drag, G>)>
    where
        G: Fn(&Drag) -> E + 'static,
    {
        self.on(handler)
    }
}
