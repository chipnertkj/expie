//! Modifier keys.

/// Modifier keys that are held during an event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each key is held independently of the others"
)]
pub struct Modifiers {
    /// Either of the Shift keys.
    pub shift: bool,
    /// Either of the Control keys.
    pub control: bool,
    /// Either of the Alt keys, called Option on macOS.
    pub alt: bool,
    /// Either of the system keys, also known as Super, Windows or Command.
    pub system: bool,
}
