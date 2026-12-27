//! Seeding of forward equations.

use crate::{
    DenseKey, ForwardEq,
    solve::{seed::SeededSystem, var_table::VarId, watch_map::EqWatchIndex},
};

/// A [`ForwardEq`] that has been [seeded].
///
/// [seeded]: super
///
/// Carries an index (relative to the source [`System`]) for identification.
///
/// [`System`]: crate::System
#[derive(Debug)]
pub(in crate::solve) struct SeededForwardEq<V> {
    /// The [`ForwardEq`] that has been seeded.
    pub(in crate::solve) inner: ForwardEq<VarId, V>,
    /// The index of the [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: usize,
}

impl<K, V> SeededSystem<K, V> {
    /// Seeds a [`ForwardEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on its input variables.
    pub(super) fn seed_forward_eq(&mut self, forward_eq: ForwardEq<K, V>)
    where
        K: DenseKey,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Forward(self.forward_eqs.len());
        let inner = forward_eq.map_vars(|key| self.vars.mention(key));
        let vars @ [_, &lhs, &rhs] = inner.vars();
        for var in [lhs, rhs] {
            self.watching.mention(var, eq);
        }
        for &var in vars {
            self.recorded.mention(var, eq);
        }
        self.forward_eqs.push(SeededForwardEq { inner, eq_index });
    }
}
