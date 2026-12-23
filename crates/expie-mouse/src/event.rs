//! Events of the mouse.
//!
//! All positions and distances are in scene units, the unit of lengths without
//! a suffix, such as in `frame(56, 28)`. Positions start at the top left corner
//! of the contents of the window.

use expie_input::Modifiers;
use expie_paint::kurbo::{Point, Rect, Vec2};

mod button;

pub use self::button::MouseButton;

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
    /// The smallest box around the area that handles this event.
    pub area: Rect,
    /// Position of the mouse in the window.
    pub position: Point,
    /// Modifier keys held at the time of the press.
    pub modifiers: Modifiers,
}

/// A button is no longer held.
///
/// Sent to the innermost of the pressed areas that handles it, wherever the
/// mouse is. Follows the [`MouseClick`] or the last [`MouseDrag`] of the same
/// press. Also sent when the system takes the mouse away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseRelease {
    /// The smallest box around the area that handles this event.
    pub area: Rect,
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
/// [`MouseArea::on_mouse_click_with`]: crate::term::MouseArea::on_mouse_click_with
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseClick {
    /// The smallest box around the area that handles this event.
    pub area: Rect,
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
    /// The smallest box around the area that handles this event.
    pub area: Rect,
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
/// [`MouseArea::on_mouse_drag_with`]: crate::term::MouseArea::on_mouse_drag_with
///
/// # Examples
///
/// A fader can add up [`Self::delta`] to follow the mouse at any size, and move
/// slower while Shift is held:
///
/// ```
/// use expie_mouse::event::MouseDrag;
///
/// /// Move a fader with values from 0 to 1.
/// fn move_fader(value: f64, drag: &MouseDrag) -> f64 {
///     let speed = if drag.modifiers.shift { 0.1 } else { 1. };
///     (value - speed * drag.delta.y / drag.area.height()).clamp(0., 1.)
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseDrag {
    /// The smallest box around the area that handles this event.
    pub area: Rect,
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
    /// Sent when the button is released, or when the system takes the mouse
    /// away.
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
    /// The smallest box around the area that handles this event.
    pub area: Rect,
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
    /// Exact distance, reported by touchpads.
    Distance(Vec2),
}
