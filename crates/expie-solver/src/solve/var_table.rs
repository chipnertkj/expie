//! Dense variable storage.

use crate::{DenseKey, solve::packed_index::PackedIndex};

/// An error indicating that a variable is already bound to a different value.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("variable `{target:?}` is already bound to `{has}`, tried binding to `{tried}`")]
pub struct BindError<K, V> {
    /// The variable that is already bound.
    pub target: K,
    /// The value currently assigned to the variable.
    pub has: V,
    /// The value used in the attempted re-bind.
    pub tried: V,
    /// The index of the constraint which determined the current value.
    pub origin: usize,
}

/// Position of a variable in a [`VarTable`].
///
/// Allocated consecutively in the order variables are first mentioned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::solve) struct VarId(PackedIndex);

impl VarId {
    /// Get the position as an index.
    #[must_use = "getter"]
    pub(in crate::solve) const fn index(self) -> usize {
        self.0.get()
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
// PERF: Contiguous tables instead of hash maps. Hashing keys on every lookup
// dominated layout (1000 frames took ~11 ms to finalize, now ~2 ms).
#[derive(Debug, Clone)]
pub(in crate::solve) struct VarTable<K, V> {
    /// Maps [`DenseKey::index`] to the variable, if it has been mentioned.
    ids: Vec<Option<VarId>>,
    /// Key of each variable.
    keys: Vec<K>,
    /// Binding of each variable, if its value is known.
    bindings: Vec<Option<Binding<V>>>,
}

impl<K, V> Default for VarTable<K, V> {
    fn default() -> Self {
        Self {
            ids: Vec::new(),
            keys: Vec::new(),
            bindings: Vec::new(),
        }
    }
}

impl<K, V> VarTable<K, V> {
    /// Create a table in which the keys of every pair share one variable.
    ///
    /// The variable is known by the key that was mentioned first.
    ///
    /// # Panics
    /// If the table exceeds the range of a [`PackedIndex`].
    #[must_use = "constructor"]
    pub(in crate::solve) fn merged<'a>(pairs: impl IntoIterator<Item = [&'a K; 2]>) -> Self
    where
        K: DenseKey + 'a,
    {
        let mut table = Self::default();
        // Variable that each variable was merged into, or itself.
        // Always refers to an earlier variable, so the first one of a group is
        // its root.
        let mut parents: Vec<VarId> = Vec::new();
        for pair in pairs {
            let [a, b] = pair.map(|key| {
                let var = table.mention(key.clone());
                if var.index() == parents.len() {
                    parents.push(var);
                }
                find_root(&mut parents, var)
            });
            let (first, second) = if a.index() <= b.index() {
                (a, b)
            } else {
                (b, a)
            };
            parents[second.index()] = first;
        }
        // Keep only the roots, moving them to the front of the table.
        let mut roots = 0;
        for index in 0..parents.len() {
            let parent = parents[index].index();
            parents[index] = if parent == index {
                table.keys.swap(roots, index);
                roots += 1;
                VarId(PackedIndex::new(roots - 1))
            } else {
                // Earlier entries have already been replaced.
                parents[parent]
            };
        }
        table.keys.truncate(roots);
        table.bindings.truncate(roots);
        for var in table.ids.iter_mut().flatten() {
            *var = parents[var.index()];
        }
        table
    }

    /// Get the number of variables mentioned so far.
    #[must_use = "length check"]
    pub(in crate::solve) const fn len(&self) -> usize {
        self.keys.len()
    }

    /// Get the variable for `key`, adding it to the table if this is the first
    /// mention.
    ///
    /// # Panics
    /// If the table exceeds the range of a [`PackedIndex`].
    pub(in crate::solve) fn mention(&mut self, key: K) -> VarId
    where
        K: DenseKey,
    {
        let index = key.index();
        if index >= self.ids.len() {
            self.ids.resize(index + 1, None);
        }
        *self.ids[index].get_or_insert_with(|| {
            let id = VarId(PackedIndex::new(self.keys.len()));
            self.keys.push(key);
            self.bindings.push(None);
            id
        })
    }

    /// Get the variable for `key`, if it has been mentioned.
    #[must_use = "getter"]
    pub(in crate::solve) fn find(&self, key: &K) -> Option<VarId>
    where
        K: DenseKey,
    {
        self.ids.get(key.index()).copied().flatten()
    }

    /// Get the key of a variable.
    #[must_use = "getter"]
    pub(in crate::solve) fn key(&self, var: VarId) -> &K {
        &self.keys[var.index()]
    }

    /// Get the binding of a variable, if its value is known.
    #[must_use = "getter"]
    pub(in crate::solve) fn binding(&self, var: VarId) -> Option<&Binding<V>> {
        self.bindings[var.index()].as_ref()
    }

    /// Get the value assigned to a variable, if known.
    #[must_use = "getter"]
    pub(in crate::solve) fn value(&self, var: VarId) -> Option<&V> {
        self.binding(var).map(|binding| &binding.value)
    }

    /// Bind a value to a variable.
    ///
    /// `origin` is the index of the constraint which determined the value.
    ///
    /// # Errors
    /// If the variable is already bound, even if the values are equal.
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
                origin: existing.origin.get(),
            })
        } else {
            *slot = Some(Binding { value, origin });
            Ok(())
        }
    }

    /// Whether every mentioned variable is bound.
    #[must_use = "getter"]
    pub(in crate::solve) fn is_bound(&self) -> bool {
        self.bindings.iter().all(Option::is_some)
    }

    /// Iterate over the variables which are not bound yet.
    pub(in crate::solve) fn unbound(&self) -> impl Iterator<Item = VarId> {
        self.bindings
            .iter()
            .enumerate()
            .filter(|(_, binding)| binding.is_none())
            .map(|(index, _)| VarId(PackedIndex::new(index)))
    }

    /// Iterate over the variable-value pairs of every bound variable.
    pub(in crate::solve) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.keys
            .iter()
            .zip(&self.bindings)
            .filter_map(|(key, binding)| Some((key, &binding.as_ref()?.value)))
    }
}

/// Follow `parents` to the root of the group that contains `var`.
fn find_root(parents: &mut [VarId], mut var: VarId) -> VarId {
    while parents[var.index()] != var {
        // PERF: Skipping every other parent keeps the paths short.
        let next = parents[parents[var.index()].index()];
        parents[var.index()] = next;
        var = next;
    }
    var
}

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
