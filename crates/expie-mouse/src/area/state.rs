//! What the mouse is doing with an area.

use expie_elab::StableId;
use expie_input::area::ReadState;

use crate::Mouse;

/// What the mouse is doing with an area, for example to highlight a button
/// under it.
///
/// Can be used with any host that has a [`Mouse`] in its store.
///
/// # Examples
///
/// ```
/// use expie_input::term_prelude::*;
/// use expie_mouse::term_prelude::*;
///
/// let label = area().contents(|mouse: MouseState| if mouse.hovered { "Mute" } else { "M" });
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MouseState {
    /// Whether the mouse is over the area, or over another area inside of it.
    pub hovered: bool,
    /// Whether the main button was pressed on the area, or on another area
    /// inside of it, and is still held.
    ///
    /// Stays `true` when the mouse leaves the area. Releasing the button there
    /// is not a click, so a button should look pressed only if
    /// [`Self::hovered`] is also `true`.
    pub pressed: bool,
    /// Whether the area is handling a [`MouseDrag`] that has not ended yet.
    ///
    /// [`MouseDrag`]: crate::event::MouseDrag
    pub dragged: bool,
}

impl<S: AsRef<Mouse>> ReadState<S> for MouseState {
    fn read(store: &S, area: StableId) -> Self {
        let mouse = store.as_ref();
        Self {
            hovered: mouse.is_hovered(area),
            pressed: mouse.is_pressed(area),
            dragged: mouse.is_dragged(area),
        }
    }
}
