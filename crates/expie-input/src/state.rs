//! State that the contents of an area can depend on.

use expie_elab::{StableId, for_each_tuple_12};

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

/// Used by areas with contents that do not depend on any state.
impl<S> ReadState<S> for () {
    fn read(_store: &S, _area: StableId) -> Self {}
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
