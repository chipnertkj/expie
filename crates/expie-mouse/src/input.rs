//! Input reported by a window.

use std::time::Duration;

use expie_input::{Areas, Modifiers};
use expie_paint::kurbo::Point;

use crate::{Mouse, MouseBinding, MouseButton, WheelDelta};

/// Something that the mouse did in a window.
///
/// Apps pass it to [`Mouse::handle`].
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
/// Positions are in physical pixels, starting at the top left corner of the
/// contents of the window.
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

/// What an app should do after [`Mouse::handle`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct MouseResponse<E> {
    /// Effects to apply to the state of the app, in this order.
    pub effects: Vec<E>,
    /// Whether a new pass is needed, either to show a different state of areas
    /// or to continue a drag.
    pub redraw: bool,
}

impl Mouse {
    /// Update the mouse, and send the resulting events.
    ///
    /// Uses the areas and effects of the pass that is currently shown. Movement
    /// during a drag is only sent by [`Self::drag`], which should be called
    /// before building the next pass.
    pub fn handle<'a, E, B>(
        &mut self,
        input: MouseInput,
        areas: &Areas,
        bindings: &'a [B],
    ) -> MouseResponse<E>
    where
        E: 'static,
        &'a MouseBinding<E>: TryFrom<&'a B>,
    {
        let MouseInput {
            kind,
            modifiers,
            time,
        } = input;
        self.modifiers = modifiers;
        self.time = time;
        let (effects, redraw) = match kind {
            MouseInputKind::Move(position) => {
                let changed = self.move_to(areas, Some(position));
                (Vec::new(), changed || self.has_press())
            }
            MouseInputKind::Leave => (Vec::new(), self.move_to(areas, None)),
            MouseInputKind::Press(button, position) => {
                self.move_to(areas, Some(position));
                (Vec::from_iter(self.press(button, bindings)), true)
            }
            MouseInputKind::Release(button, position) => {
                self.move_to(areas, Some(position));
                (self.release(button, areas, bindings), true)
            }
            MouseInputKind::Wheel(delta, position) => {
                let changed = self.move_to(areas, Some(position));
                let effect = self.wheel(delta, bindings);
                let redraw = changed || effect.is_some();
                (Vec::from_iter(effect), redraw)
            }
            MouseInputKind::Cancel => (self.cancel(bindings), true),
        };
        MouseResponse { effects, redraw }
    }
}
