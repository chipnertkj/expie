//! Preferences used while handling mouse input.

use std::time::Duration;

use crate::platform;

/// Preferences of the user or the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSettings {
    /// Distance that the mouse has to move from where a button was pressed
    /// for the press to become a [`MouseDrag`](crate::event::MouseDrag).
    ///
    /// Keeps a slightly unsteady press a [`MouseClick`]. Uses scene units.
    ///
    /// [`MouseClick`]: crate::event::MouseClick
    pub drag_threshold: f64,
    /// The longest time between two presses of a [`MouseDoubleClick`](crate::event::MouseDoubleClick).
    pub double_click_time: Duration,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self {
            drag_threshold: 4.,
            double_click_time: Duration::from_millis(500),
        }
    }
}

impl MouseSettings {
    /// Get the settings of the user, or the default ones where the system does
    /// not have them.
    #[must_use = "constructor"]
    pub fn from_system() -> Self {
        Self {
            double_click_time: platform::double_click_time(),
            ..Self::default()
        }
    }
}
