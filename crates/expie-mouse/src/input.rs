//! Input reported by a window.

use std::time::Duration;

use expie_input::Modifiers;
use expie_paint::kurbo::Point;

use crate::{MouseButton, WheelDelta};

/// Something that the mouse did in a window.
///
/// Apps pass it to [`Mouse::handle`].
///
/// [`Mouse::handle`]: crate::Mouse::handle
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseInput {
    /// What the mouse did.
    pub kind: MouseInputKind,
    /// Modifier keys that were held at that time.
    pub modifiers: Modifiers,
    /// When it happened, relative to any fixed point in time.
    pub time: Duration,
}

/// Kinds of [`MouseInput`].
///
/// Positions and distances are in physical pixels, starting at the top left
/// corner of the contents of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MouseInputKind {
    /// The mouse moved to a position, which is outside of the window if it was
    /// left while holding a button.
    Move(Point),
    /// The mouse left the window. If a button is held, this is reported only
    /// after it is released.
    Leave,
    /// A button was pressed at a position.
    Press(MouseButton, Point),
    /// A button was released at a position.
    Release(MouseButton, Point),
    /// The mouse wheel was turned at a position.
    Wheel(WheelDelta, Point),
    /// The system took the mouse away while a button was held, for example to
    /// show a dialog. No button is held anymore.
    Cancel,
}

impl MouseInputKind {
    /// Multiply all positions and distances by `factor`.
    pub(crate) fn scale(self, factor: f64) -> Self {
        let scale = |position: Point| (position.to_vec2() * factor).to_point();
        match self {
            Self::Move(position) => Self::Move(scale(position)),
            Self::Leave => Self::Leave,
            Self::Press(button, position) => Self::Press(button, scale(position)),
            Self::Release(button, position) => Self::Release(button, scale(position)),
            Self::Wheel(delta, position) => {
                let delta = match delta {
                    WheelDelta::Steps(steps) => WheelDelta::Steps(steps),
                    WheelDelta::Distance(distance) => WheelDelta::Distance(distance * factor),
                };
                Self::Wheel(delta, scale(position))
            }
            Self::Cancel => Self::Cancel,
        }
    }
}

/// What an app should do after [`Mouse::handle`].
///
/// [`Mouse::handle`]: crate::Mouse::handle
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct MouseResponse<E> {
    /// Effects to apply to the state of the app, in this order.
    pub effects: Vec<E>,
    /// Whether a new pass is needed, either to show a different state of areas
    /// or to continue a drag.
    pub redraw: bool,
}
