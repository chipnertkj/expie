//! Buttons of the mouse.

/// Button of the mouse.
///
/// Named after what the button is for. A user who swaps the left and right
/// button still presses [`Self::Main`] to click.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// Selects and moves things. Usually the left button.
    #[default]
    Main,
    /// Opens menus. Usually the right button.
    Secondary,
    /// Usually the mouse wheel, when pressed.
    Middle,
    /// Goes to the previous page. Usually the thumb button closer to the user.
    Back,
    /// Goes to the next page. Usually the thumb button further from the user.
    Forward,
    /// Any other button, with its number on the mouse. The first one is 6.
    ///
    /// Windows only reports the five buttons above. Drivers of mice with more
    /// buttons usually let the user assign keys to them.
    Other(u8),
}
