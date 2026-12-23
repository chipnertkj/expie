//! Events of the mouse.

use expie_elab::{EffectDialect, StableId};
use expie_input::{Event, Modifiers, event::Handler};
use expie_paint::kurbo::{Point, Vec2};

use crate::MouseButton;

/// A button was pressed.
///
/// Sent to the innermost of the areas under the mouse that handles it. Clicks
/// and drags start with this event, and end with a [`MouseRelease`].
///
/// # Examples
///
/// Automation can be recorded for as long as a fader is held, even if it does
/// not move:
///
/// ```
/// use expie_input::term_prelude::*;
/// use expie_mouse::term_prelude::*;
///
/// #[derive(Clone)]
/// enum Msg {
///     Touch,
///     LetGo,
/// }
///
/// let fader = area(())
///     .on_mouse_press(Msg::Touch)
///     .on_mouse_release(Msg::LetGo);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MousePress {
    /// Position of the mouse in the window.
    pub position: Point,
    /// Modifier keys held at the time of the press.
    pub modifiers: Modifiers,
}

/// A button is no longer held.
///
/// Sent to the innermost of the pressed areas that handles it, wherever the
/// mouse is. Follows the [`MouseClick`] or the last [`MouseDrag`] of the same
/// press. Also sent when the press is [cancelled](crate::Mouse::cancel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseRelease {
    /// The last known position of the mouse.
    pub position: Point,
    /// Modifier keys held at the time of the release.
    pub modifiers: Modifiers,
}

/// A button was pressed and released within the same area.
///
/// Sent to the innermost area that contained the mouse both times.
///
/// Using [`Area::on`] with this event handles clicks of the main button. For
/// other buttons, use [`MouseArea::on_mouse_click_with`].
///
/// [`Area::on`]: expie_input::term::Area::on
/// [`MouseArea::on_mouse_click_with`]: crate::MouseArea::on_mouse_click_with
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseClick {
    /// Position of the mouse in the window, at the time of the release.
    pub position: Point,
    /// Modifier keys held at the time of the release.
    pub modifiers: Modifiers,
}

/// An area was clicked twice in a row.
///
/// Sent instead of the second [`MouseClick`], unless a closer area only handles
/// single clicks. The two clicks have to be within
/// [`MouseSettings::double_click_time`] of each other, and no further apart
/// than [`MouseSettings::drag_threshold`].
///
/// [`MouseSettings::double_click_time`]: crate::MouseSettings::double_click_time
/// [`MouseSettings::drag_threshold`]: crate::MouseSettings::drag_threshold
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseDoubleClick {
    /// Position of the mouse in the window, at the time of the last release.
    pub position: Point,
    /// Modifier keys held at the time of the last release.
    pub modifiers: Modifiers,
}

/// The mouse was moved while holding a button.
///
/// Sent to the area that the button was pressed on, even after the mouse
/// leaves it. A press that was handled as a drag does not end in a
/// [`MouseClick`]. Other buttons do nothing during a drag.
///
/// Using [`Area::on`] with this event handles drags with the main button. For
/// other buttons, use [`MouseArea::on_mouse_drag_with`].
///
/// [`Area::on`]: expie_input::term::Area::on
/// [`MouseArea::on_mouse_drag_with`]: crate::MouseArea::on_mouse_drag_with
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

/// The mouse wheel was turned, or two fingers were moved on a touchpad.
///
/// Sent to the innermost of the areas under the mouse that handles it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseWheel {
    /// Position of the mouse in the window.
    pub position: Point,
    /// How far to move the contents or a value.
    pub delta: WheelDelta,
    /// Modifier keys held at the time of this event.
    pub modifiers: Modifiers,
}

/// Distance of a [`MouseWheel`] event.
///
/// Uses the direction in which the view moves over its contents: right and down
/// are positive. Turning the mouse wheel away from the user moves the view up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WheelDelta {
    /// Number of steps that the mouse wheel was turned by.
    ///
    /// Precise mouse wheels report fractions of a step. Windows also reports
    /// fractions for touchpads.
    Steps(Vec2),
    /// Distance in physical pixels, reported by touchpads.
    Pixels(Vec2),
}

/// Handler of a mouse event, or a setting used while handling it.
///
/// Apps that also use events from other crates should make this a variant of
/// their own [`EffectDialect::Binding`].
#[derive(Debug)]
#[non_exhaustive]
pub enum MouseBinding<E> {
    /// Handler of [`MousePress`].
    Press {
        /// The button that has to be pressed.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MousePress, E>,
    },
    /// Handler of [`MouseRelease`].
    Release {
        /// The button that has to be released.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseRelease, E>,
    },
    /// Handler of [`MouseClick`].
    Click {
        /// The button that has to be clicked.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseClick, E>,
    },
    /// Handler of [`MouseDoubleClick`].
    DoubleClick {
        /// The button that has to be clicked.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseDoubleClick, E>,
    },
    /// Handler of [`MouseDrag`].
    Drag {
        /// The button that has to be held.
        button: MouseButton,
        /// The function to call.
        handler: Handler<MouseDrag, E>,
    },
    /// Handler of [`MouseWheel`].
    Wheel(Handler<MouseWheel, E>),
    /// Drag threshold of a single area, set by [`MouseDragThreshold`].
    ///
    /// [`MouseDragThreshold`]: crate::MouseDragThreshold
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
            Self::Press { button, handler } => MouseBinding::Press {
                button,
                handler: handler.map(map),
            },
            Self::Release { button, handler } => MouseBinding::Release {
                button,
                handler: handler.map(map),
            },
            Self::Click { button, handler } => MouseBinding::Click {
                button,
                handler: handler.map(map),
            },
            Self::DoubleClick { button, handler } => MouseBinding::DoubleClick {
                button,
                handler: handler.map(map),
            },
            Self::Drag { button, handler } => MouseBinding::Drag {
                button,
                handler: handler.map(map),
            },
            Self::Wheel(handler) => MouseBinding::Wheel(handler.map(map)),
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

/// Event that is caused by one of the buttons.
pub(crate) trait ButtonEvent: Sized {
    /// Get the handler of this event, and its button.
    fn button_handler<E>(binding: &MouseBinding<E>) -> Option<(MouseButton, &Handler<Self, E>)>;
}

/// Find the handler attached to `area` for events caused by `button`.
///
/// The last one is returned if there are several.
pub(crate) fn find_handler<'a, Ev, E, B>(
    bindings: &'a [B],
    area: StableId,
    button: MouseButton,
) -> Option<&'a Handler<Ev, E>>
where
    Ev: ButtonEvent + 'static,
    E: 'static,
    &'a MouseBinding<E>: TryFrom<&'a B>,
{
    let mut bindings = bindings.iter().rev();
    bindings.find_map(|binding| {
        let binding: &MouseBinding<E> = binding.try_into().ok()?;
        let (pressed, handler) = Ev::button_handler(binding)?;
        (pressed == button && handler.area() == area).then_some(handler)
    })
}

/// Implement events that are caused by one of the buttons.
macro_rules! impl_button_event {
    ($event:ty, $binding:ident) => {
        impl ButtonEvent for $event {
            fn button_handler<E>(
                binding: &MouseBinding<E>,
            ) -> Option<(MouseButton, &Handler<Self, E>)> {
                match binding {
                    MouseBinding::$binding { button, handler } => Some((*button, handler)),
                    _ => None,
                }
            }
        }

        impl Event for $event {
            type Binding<E: 'static> = MouseBinding<E>;

            fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
                let button = MouseButton::Main;
                MouseBinding::$binding { button, handler }
            }

            fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
                let (button, handler) = Self::button_handler(binding)?;
                (button == MouseButton::Main).then_some(handler)
            }
        }
    };
}

impl_button_event!(MousePress, Press);
impl_button_event!(MouseRelease, Release);
impl_button_event!(MouseClick, Click);
impl_button_event!(MouseDoubleClick, DoubleClick);
impl_button_event!(MouseDrag, Drag);

impl Event for MouseWheel {
    type Binding<E: 'static> = MouseBinding<E>;

    fn bind<E: 'static>(handler: Handler<Self, E>) -> Self::Binding<E> {
        MouseBinding::Wheel(handler)
    }

    fn handler<E: 'static>(binding: &Self::Binding<E>) -> Option<&Handler<Self, E>> {
        match binding {
            MouseBinding::Wheel(handler) => Some(handler),
            _ => None,
        }
    }
}
