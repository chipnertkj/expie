//! Dense variable storage.

use crate::{DenseKey, DenseMap, solve::packed_index::PackedIndex};

/// An error indicating that a variable is already bound.
///
/// See [`VarTable::bind`].
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("variable `{target:?}` is already bound to `{has}`, tried binding to `{tried}`")]
pub struct BindError<K, V> {
    /// The variable that is already bound.
    pub target: K,
    /// The value currently assigned to the variable.
    pub has: V,
    /// The value used in the attempted re-bind.
    pub tried: V,
}

/// Position of a variable in a [`VarTable`].
///
/// Positions are allocated consecutively, in the order variables are first
/// mentioned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::solve) struct VarId(PackedIndex);

impl VarId {
    /// Get the position as an index.
    #[must_use = "getter"]
    pub(in crate::solve) const fn index(self) -> usize {
        let Self(packed) = self;
        packed.raw()
    }
}

/// The value of a bound variable.
#[derive(Debug, Clone, Copy)]
pub(in crate::solve) struct Binding<V> {
    /// The value assigned to the variable.
    pub(in crate::solve) value: V,
    /// The index of the [`Constraint`] in the source [`System`] that
    /// determined the value.
    ///
    /// [`Constraint`]: crate::Constraint
    /// [`System`]: crate::System
    pub(in crate::solve) origin: PackedIndex,
}

/// A structure mapping variables in a [`System`] to values.
///
/// [`System`]: crate::System
// PERF: Uses contiguous tables instead of hash maps.
// Hashing the key on every lookup dominates solve time!
#[derive(Debug, Clone)]
pub(in crate::solve) struct VarTable<K, V> {
    /// Maps each key to the variable.
    /// [`None`] if the variable has not been mentioned yet.
    ids: DenseMap<K, Option<VarId>>,
    /// Key mapped to each variable.
    keys: Vec<K>,
    /// Binding of each variable.
    /// [`None`] if the value of the variable is unknown.
    bindings: Vec<Option<Binding<V>>>,
}

impl<K, V> Default for VarTable<K, V> {
    fn default() -> Self {
        Self {
            ids: DenseMap::default(),
            keys: Vec::new(),
            bindings: Vec::new(),
        }
    }
}

impl<K, V> VarTable<K, V> {
    /// Get the number of variables mentioned so far.
    #[must_use = "length check"]
    pub(in crate::solve) const fn len(&self) -> usize {
        self.keys.len()
    }

    /// Get the variable mapped to `key`.
    /// If this is the first mention of `key`, the key is pushed to the table.
    ///
    /// # Panics
    /// Panics when the number of variables exceeds the range of a
    /// [`PackedIndex`].
    pub(in crate::solve) fn mention(&mut self, key: K) -> VarId
    where
        K: DenseKey,
    {
        let entry = self.ids.get_mut_or_default(&key);
        // Get or insert the variable for `key`.
        *entry.get_or_insert_with(|| {
            // Allocate new id.
            let id = VarId(PackedIndex::new(self.keys.len()));
            self.keys.push(key);
            self.bindings.push(None);
            id
        })
    }

    /// Get the variable mapped to `key`.
    ///
    /// Returns [`None`] if the key has not been mentioned yet.
    #[must_use = "getter"]
    pub(in crate::solve) fn find(&self, key: &K) -> Option<VarId>
    where
        K: DenseKey,
    {
        // The outer `Option` is `None` if the map has no entry for `key`. The
        // inner `Option` is `None` if the entry was only added because a key
        // with a higher index was mentioned.
        self.ids.get(key).copied().flatten()
    }

    /// Get the key mapped to a variable.
    #[must_use = "getter"]
    pub(in crate::solve) fn key(&self, var: VarId) -> &K {
        &self.keys[var.index()]
    }

    /// Get the binding of a variable.
    ///
    /// Returns [`None`] if the value of the variable is unknown.
    #[must_use = "getter"]
    pub(in crate::solve) fn binding(&self, var: VarId) -> Option<&Binding<V>> {
        self.bindings[var.index()].as_ref()
    }

    /// Get the value assigned to a variable.
    ///
    /// Returns [`None`] if the value of the variable is unknown.
    #[must_use = "getter"]
    pub(in crate::solve) fn value(&self, var: VarId) -> Option<&V> {
        self.binding(var).map(|binding| &binding.value)
    }

    /// Get the value assigned to the variable mapped to `key`.
    ///
    /// Returns [`None`] if the value of the variable is unknown, or if the key
    /// has not been mentioned yet.
    #[must_use = "getter"]
    pub(in crate::solve) fn value_keyed(&self, key: &K) -> Option<&V>
    where
        K: DenseKey,
    {
        self.value(self.find(key)?)
    }

    /// Bind a value to a variable that is *not bound yet*.
    ///
    /// `origin` is the index of the [`Constraint`] in the source [`System`]
    /// that determined the value.
    ///
    /// [`Constraint`]: crate::Constraint
    /// [`System`]: crate::System
    ///
    /// # Errors
    /// - [`BindError`] when the variable is already bound, even if the values
    ///   are equal.
    ///
    /// [`Ok`] always means that the variable was newly bound, so the
    /// caller can record each variable in the [`BindLog`] only once.
    /// The caller decides whether [`BindError::has`] conflicts with `value`.
    ///
    /// [`BindLog`]: crate::solve::bind_log::BindLog
    pub(in crate::solve) fn bind(
        &mut self,
        var: VarId,
        value: V,
        origin: PackedIndex,
    ) -> Result<(), BindError<K, V>>
    where
        K: Clone,
        V: Clone,
    {
        let slot = &mut self.bindings[var.index()];
        if let Some(existing) = slot {
            Err(BindError {
                target: self.keys[var.index()].clone(),
                has: existing.value.clone(),
                tried: value,
            })
        } else {
            *slot = Some(Binding { value, origin });
            Ok(())
        }
    }

    /// Whether every variable mentioned so far is bound.
    #[must_use = "getter"]
    pub(in crate::solve) fn is_bound(&self) -> bool {
        self.bindings.iter().all(Option::is_some)
    }

    /// Iterate over the variables which are currently unbound.
    pub(in crate::solve) fn unbound(&self) -> impl Iterator<Item = VarId> {
        self.bindings
            .iter()
            .enumerate()
            .filter(|(_, binding)| binding.is_none())
            .map(|(index, _)| VarId(PackedIndex::new(index)))
    }

    /// Iterate over the key-value pairs of every variable currently bound.
    pub(in crate::solve) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.keys
            .iter()
            .zip(&self.bindings)
            .filter_map(|(key, binding)| Some((key, &binding.as_ref()?.value)))
    }
}

/// Convert a [`VarTable`] into an iterator over the key-value pairs of every
/// variable currently bound.
impl<K, V> IntoIterator for VarTable<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.keys
            .into_iter()
            .zip(self.bindings)
            .filter_map(|(key, binding)| Some((key, binding?.value)))
            .collect::<Vec<_>>()
            .into_iter()
    }
}
