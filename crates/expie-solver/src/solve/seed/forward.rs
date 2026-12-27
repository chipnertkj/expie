//! Seeding of forward equations.

use std::hash::Hash;

use crate::{
    DenseKey, ForwardEq,
    solve::{seed::SeededSystem, watch_map::EqWatchIndex},
};

/// A [`ForwardEq`] that has been [seeded].
///
/// [seeded]: super
///
/// Carries an index (relative to the source [`System`]) for identification.
///
/// [`System`]: crate::System
#[derive(Debug)]
pub(in crate::solve) struct SeededForwardEq<K, V> {
    /// The [`ForwardEq`] that has been seeded.
    pub(in crate::solve) inner: ForwardEq<K, V>,
    /// The index of the [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: usize,
}

impl<K, V> SeededSystem<K, V> {
    /// Seeds a [`ForwardEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on its input variables.
    pub(super) fn seed_forward_eq(&mut self, inner: ForwardEq<K, V>)
    where
        K: DenseKey + Hash,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Forward(self.forward_eqs.len());
        let vars @ [_, lhs, rhs] = inner.vars();
        for var in [lhs, rhs] {
            self.watching.mention(var.clone(), eq);
        }
        for var in vars {
            self.recorded.mention(var.clone(), eq);
        }
        self.forward_eqs.push(SeededForwardEq { inner, eq_index });
    }
}
