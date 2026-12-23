//! State that the contents of an area can depend on.

use expie_elab::{StableId, for_each_tuple_12};
use expie_paint::kurbo::Point;

use crate::{Areas, InputStore};

/// State of the pointer, kept by an app between passes.
///
/// A new pass reads it through an [`InputStore`]. An app updates it whenever
/// the pointer moves, using the [`Areas`] that are currently shown.
///
/// The layout of a new pass may place a different area under the pointer. Call
/// [`Self::update`] before showing the pass, and repeat the pass once if the
/// state has changed.
#[derive(Debug, Clone, Default)]
pub struct InputState {
    /// Position of the pointer, if it is inside of the window.
    pointer: Option<Point>,
    /// The area under the pointer, followed by all areas around it.
    hovered: Vec<StableId>,
}

impl InputState {
    /// Move the pointer to `position`, or outside of the window if it is
    /// [`None`].
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn move_pointer(&mut self, areas: &Areas, position: Option<Point>) -> bool {
        self.pointer = position;
        self.update(areas)
    }

    /// Update the state to match a different set of `areas`.
    ///
    /// Returns `true` if this changes the state of any area.
    pub fn update(&mut self, areas: &Areas) -> bool {
        let top = self.pointer.and_then(|position| areas.at(position));
        let hovered = top.map(|area| areas.outwards(area).collect());
        let previous = std::mem::replace(&mut self.hovered, hovered.unwrap_or_default());
        previous != self.hovered
    }

    /// Check if the pointer is over an area, or over another area inside of it.
    #[must_use = "getter"]
    pub fn is_hovered(&self, area: StableId) -> bool {
        self.hovered.contains(&area)
    }
}

/// State that can be passed to the contents of an area using [`area_with`].
///
/// Implemented for each kind of state, using the part of the store `S` that it
/// comes from. Tuples read several kinds of state, in any order.
///
/// [`area_with`]: crate::term::area_with
pub trait ReadState<S> {
    /// Get the state of an area.
    fn read(store: &S, area: StableId) -> Self;
}

/// State passed to the contents of an [`area()`], for example to highlight a
/// button under the pointer.
///
/// [`area()`]: crate::term::area()
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AreaState {
    /// Whether the pointer is over the area, or over another area inside of it.
    pub hovered: bool,
}

impl<S: AsRef<InputStore>> ReadState<S> for AreaState {
    fn read(store: &S, area: StableId) -> Self {
        let state = store.as_ref().state();
        Self {
            hovered: state.is_hovered(area),
        }
    }
}

/// Implement [`ReadState`] for a tuple of states.
macro_rules! impl_tuple_state {
    ($($name:ident),* $(,)?) => {
        impl<STORE, $($name: ReadState<STORE>),*> ReadState<STORE> for ($($name),*,) {
            fn read(store: &STORE, area: StableId) -> Self {
                ($($name::read(store, area)),*,)
            }
        }
    };
}

for_each_tuple_12!(impl_tuple_state);
