//! Events of the mouse.

use expie_elab::{EffectDialect, StableId};
use expie_input::{Event, Modifiers, event::Handler};
use expie_paint::kurbo::{Point, Vec2};

/// The main button was pressed and released within the same area.
///
/// Sent to the innermost area that contained the mouse both times.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseClick {
    /// Position of the mouse in the window, at the time of the release.
    pub position: Point,
    /// Modifier keys held at the time of the release.
    pub modifiers: Modifiers,
}

/// The mouse was moved while holding the main button.
///
/// Sent to the area that the button was pressed on, even after the mouse
/// leaves it. A press that was handled as a drag does not end in a
/// [`MouseClick`].
///
/// # Examples
///
/// A fader can add up [`Self::delta`] to follow the mouse, and move slower
/// while Shift is held:
///
/// ```
/// use expie_mouse::MouseDrag;
///
/// /// Move a fader that is `height` pixels tall, with values from 0 to 1.
/// fn move_fader(value: f64, height: f64, drag: &MouseDrag) -> f64 {
///     let speed = if drag.modifiers.shift { 0.1 } else { 1. };
///     (value - speed * drag.delta.y / height).clamp(0., 1.)
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseDrag {
    /// Position of the mouse when the button was pressed.
    pub start: Point,
    /// Current position of the mouse.
    pub position: Point,
    /// Movement since the previous event of the same drag, or since
    /// [`Self::start`] for the first one.
    pub delta: Vec2,
    /// Whether this is the first event of the drag.
    ///
    /// Use it to begin an undo step or to start recording automation. The event
    /// can already contain movement.
    pub first: bool,
    /// Whether this is the last event of the drag.
    ///
    /// Sent when the button is released, or when the drag is
    /// [cancelled](crate::Mouse::cancel).
    ///
    /// A quick drag can consist of a single event that is both the first and
    /// the last one.
    pub last: bool,
    /// Modifier keys held at the time of this event.
    pub modifiers: Modifiers,
}

/// Handler of a mouse event, or a setting used while handling it.
///
/// Apps that also use events from other crates should make this a variant of
/// their own [`EffectDialect::Binding`].
#[derive(Debug, derive_more::From)]
#[non_exhaustive]
pub enum MouseBinding<E> {
    /// Handler of [`MouseClick`].
    Click(Handler<MouseClick, E>),
    /// Handler of [`MouseDrag`].
    Drag(Handler<MouseDrag, E>),
    /// Drag threshold of a single area, set by [`MouseDragThreshold`].
    ///
    /// [`MouseDragThreshold`]: crate::MouseDragThreshold
    #[from(skip)]
    DragThreshold {
        /// The area that handles the drag.
        area: StableId,
        /// Replaces [`MouseSettings::drag_threshold`].
        ///
        /// [`MouseSettings::drag_threshold`]: crate::MouseSettings::drag_threshold
        distance: f64,
    },
}

impl<E: 'static> MouseBinding<E> {
    /// Change the type of effect using `map`.
    ///
    /// Used to implement [`EffectDialect::map_effect`].
    #[must_use = "conversion"]
    pub fn map<New: 'static>(self, map: impl Fn(E) -> New + 'static) -> MouseBinding<New> {
        match self {
            Self::Click(handler) => handler.map(map).into(),
            Self::Drag(handler) => handler.map(map).into(),
            Self::DragThreshold { area, distance } => {
                MouseBinding::DragThreshold { area, distance }
            }
        }
    }
}

/// [`EffectDialect`] for apps that only use events from this crate.
#[derive(Debug, Clone, Copy)]
pub struct MouseDialect;

impl EffectDialect for MouseDialect {
    type Binding<E> = MouseBinding<E>;

    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static,
    {
        binding.map(map)
    }
}

impl Event for MouseClick {
    type Binding<E: 'static> = MouseBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        handler.into()
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match binding {
            MouseBinding::Click(handler) => Some(handler),
            _ => None,
        }
    }
}

impl Event for MouseDrag {
    type Binding<E: 'static> = MouseBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        handler.into()
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match binding {
            MouseBinding::Drag(handler) => Some(handler),
            _ => None,
        }
    }
}
