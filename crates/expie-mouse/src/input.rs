//! Input reported by a window.

use expie_input::{Areas, Modifiers};
use expie_paint::kurbo::Point;

use crate::{Mouse, MouseBinding};

/// Something that the mouse did in a window.
///
/// Apps pass it to [`Mouse::handle`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseInput {
    /// What the mouse did.
    pub kind: MouseInputKind,
    /// Modifier keys that were held at that time.
    pub modifiers: Modifiers,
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
    /// The main button was pressed at a position.
    Press(Point),
    /// The main button was released at a position.
    Release(Point),
    /// The system took the mouse away while the main button was held, for
    /// example to show a dialog.
    Cancel,
}

/// What an app should do after [`Mouse::handle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct MouseResponse<E> {
    /// Effect to apply to the state of the app.
    pub effect: Option<E>,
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
        let MouseInput { kind, modifiers } = input;
        self.modifiers = modifiers;
        let (effect, redraw) = match kind {
            MouseInputKind::Move(position) => {
                let changed = self.move_to(areas, Some(position));
                (None, changed || self.has_press())
            }
            MouseInputKind::Leave => (None, self.move_to(areas, None)),
            MouseInputKind::Press(position) => {
                self.move_to(areas, Some(position));
                self.press();
                (None, true)
            }
            MouseInputKind::Release(position) => {
                self.move_to(areas, Some(position));
                (self.release(areas, bindings), true)
            }
            MouseInputKind::Cancel => (self.cancel(bindings), true),
        };
        MouseResponse { effect, redraw }
    }
}
