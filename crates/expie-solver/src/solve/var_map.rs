//! Variable-to-value mapping.

use std::{collections::HashMap, hash::Hash, marker::PhantomData};

use crate::solve::bind_log::BindLog;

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
    pub(in crate::solve) origin: usize,
}

/// A structure mapping variables in a [`System`] to values.
///
/// [`System`]: crate::System
#[derive(Debug, Clone)]
pub(in crate::solve) struct VarMap<K, V> {
    /// The underlying hashmap.
    // PERF: Hashmap is fine for expected use cases. If key hashing dominates in perf
    // analysis, consider using dense IDs over K.
    inner: HashMap<K, Binding<V>>,
}

impl<K, V> AsMut<Self> for VarMap<K, V> {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

impl<K, V> AsRef<Self> for VarMap<K, V> {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl<K, V> VarMap<K, V> {
    /// Creates a new, empty [`VarMap`].
    #[must_use = "constructor"]
    pub(in crate::solve) fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }
}

impl<K, V> Default for VarMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> VarMap<K, V> {
    /// Wraps `Self` in a [`TrackedVarMap`] that records binds into `log`.
    #[must_use = "constructor"]
    pub const fn track<'a>(&'a mut self, log: &'a mut BindLog<K>) -> TrackedVarMap<'a, K, V> {
        TrackedVarMap {
            inner: self,
            log,
            _marker: PhantomData,
        }
    }

    /// Returns the binding of a given variable.
    #[must_use = "getter"]
    pub fn binding<'a>(&'a self, var: &'_ K) -> Option<&'a Binding<V>>
    where
        K: Eq + Hash,
    {
        self.inner.get(var)
    }

    /// Returns the value assigned to a given variable.
    #[must_use = "getter"]
    pub fn get<'a>(&'a self, var: &'_ K) -> Option<&'a V>
    where
        K: Eq + Hash,
    {
        self.binding(var).map(|binding| &binding.value)
    }

    /// Returns an iterator over the variable-value tuple pairs in the
    /// [`VarMap`].
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.inner
            .iter()
            .map(|(var, binding)| (var, &binding.value))
    }

    /// Binds a value to a variable.
    ///
    /// `origin` is the index of the [`Constraint`] in the source [`System`]
    /// that determined the value.
    ///
    /// [`Constraint`]: crate::Constraint
    /// [`System`]: crate::System
    ///
    /// # Errors
    ///
    /// If the variable is already bound to a different value, an error is
    /// returned.
    pub fn bind(&mut self, var: K, value: V, origin: usize) -> Result<(), BindError<K, V>>
    where
        K: Eq + Hash,
        V: Clone,
    {
        if let Some(existing) = self.get(&var) {
            Err(BindError {
                target: var,
                has: existing.clone(),
                tried: value,
            })
        } else {
            self.inner.insert(var, Binding { value, origin });
            Ok(())
        }
    }
}

impl<K, V> IntoIterator for VarMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner
            .into_iter()
            .map(|(var, binding)| (var, binding.value))
            .collect::<Vec<_>>()
            .into_iter()
    }
}

/// A wrapper type that records [`VarMap`] binds into a shared [`BindLog`].
pub(in crate::solve) struct TrackedVarMap<'a, K, V> {
    /// The underlying [`VarMap`].
    pub(in crate::solve) inner: &'a mut VarMap<K, V>,
    /// Shared bind log for wake work.
    pub(in crate::solve) log: &'a mut BindLog<K>,
    /// Needed for [`AsMut<VarMap<K, V>>`] impl.
    _marker: PhantomData<V>,
}

impl<K, V> AsRef<VarMap<K, V>> for TrackedVarMap<'_, K, V> {
    fn as_ref(&self) -> &VarMap<K, V> {
        self.inner
    }
}

impl<K, V> AsMut<VarMap<K, V>> for TrackedVarMap<'_, K, V> {
    fn as_mut(&mut self) -> &mut VarMap<K, V> {
        self.inner
    }
}

impl<K, V> TrackedVarMap<'_, K, V> {
    /// Returns the value assigned to a given variable.
    #[must_use = "getter"]
    pub fn get<'b>(&'b self, var: &'_ K) -> Option<&'b V>
    where
        K: Eq + Hash,
    {
        self.inner.get(var)
    }

    /// Shared bind log.
    #[must_use = "getter"]
    pub(in crate::solve) const fn log(&mut self) -> &mut BindLog<K> {
        self.log
    }

    /// Binds a value to a variable and records the key in the bind log.
    ///
    /// See [`VarMap::bind`].
    ///
    /// # Errors
    ///
    /// If the variable is already bound to a different value, an error is
    /// returned.
    pub fn bind(&mut self, var: K, value: V, origin: usize) -> Result<(), BindError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.inner.bind(var.clone(), value, origin)?;
        self.log.record(var);
        Ok(())
    }
}
