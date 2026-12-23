//! Preferences used while handling mouse input.

use std::time::Duration;

use crate::platform;

/// Preferences of the user or the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSettings {
    /// Distance that the mouse has to move from where a button was pressed
    /// for the press to become a [`MouseDrag`](crate::MouseDrag).
    ///
    /// Keeps a slightly unsteady press a [`MouseClick`](crate::MouseClick). Uses the same unit as
    /// positions of the mouse, so it should grow with the scale of the
    /// window if they do.
    pub drag_threshold: f64,
    /// The longest time between two presses of a [`MouseDoubleClick`](crate::MouseDoubleClick).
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
