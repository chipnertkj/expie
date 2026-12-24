//! Result of handling input.

/// What to do after passing input to a device, such as a mouse.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct InputResponse<E> {
    /// Effects of the handlers that were called, in the order of the calls.
    pub effects: Vec<E>,
    /// Whether a new pass is needed, either to show a different state of areas
    /// or to continue a drag.
    pub redraw: bool,
}
