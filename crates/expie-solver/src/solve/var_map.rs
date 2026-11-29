//! Variable-to-value mapping.

use std::{collections::HashMap, hash::Hash, marker::PhantomData};

use crate::Var;

/// An error indicating that a variable is already bound to a different value.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("variable `{target:?}` is already bound to `{has}`, tried binding to `{tried}`")]
pub struct BindError<K, V> {
    /// The variable that is already bound.
    pub target: Var<K>,
    /// The value currently assigned to the variable.
    pub has: V,
    /// The value used in the attempted re-bind.
    pub tried: V,
}

/// A structure mapping variables in a [`System`] to values.
///
/// [`System`]: crate::System
#[derive(Debug, Clone)]
pub(in crate::solve) struct VarMap<K, V> {
    /// The underlying hashmap.
    // PERF: Hashmap is fine for expected use cases. If key hashing dominates in perf
    // analysis, consider using dense IDs over K.
    inner: HashMap<K, V>,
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
    /// Wraps `Self` in a [`TrackedVarMap`] that tracks variables assigned by
    /// [`Self::bind`] calls.
    #[must_use = "constructor"]
    pub const fn track(&mut self) -> TrackedVarMap<&mut Self, K, V> {
        TrackedVarMap {
            inner: self,
            delta: Vec::new(),
            _marker: PhantomData,
        }
    }

    /// Returns the value assigned to a given variable.
    #[must_use = "getter"]
    pub fn get<'a>(&'a self, var: &'_ Var<K>) -> Option<&'a V>
    where
        K: Eq + Hash,
    {
        self.inner.get(var.key())
    }

    /// Returns the value assigned to a given key.
    #[must_use = "getter"]
    pub(crate) fn get_by_key<'a>(&'a self, key: &'a K) -> Option<&'a V>
    where
        K: Eq + Hash,
    {
        self.inner.get(key)
    }

    /// Returns an iterator over the variable-value tuple pairs in the
    /// [`VarMap`].
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.inner.iter()
    }

    /// Binds a value to a variable.
    ///
    /// # Errors
    ///
    /// If the variable is already bound to a different value, an error is
    /// returned.
    pub fn bind(&mut self, var: Var<K>, value: V) -> Result<(), BindError<K, V>>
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
            self.inner.insert(var.into_key(), value);
            Ok(())
        }
    }
}

impl<K, V> IntoIterator for VarMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::collections::hash_map::IntoIter<K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}

/// A wrapper type that tracks changes to a [`VarMap`].
///
/// [`VarMap`]: crate::solve::VarMap
pub(in crate::solve) struct TrackedVarMap<M, K, V> {
    /// The underlying [`VarMap`].
    inner: M,
    /// A list of variables that have been bound since the last consumption.
    delta: Vec<K>,
    /// Needed for [`AsMut<VarMap<K, V>>`] impl.
    _marker: PhantomData<V>,
}

impl<M, K, V> AsRef<VarMap<K, V>> for TrackedVarMap<M, K, V>
where
    M: AsRef<VarMap<K, V>>,
{
    fn as_ref(&self) -> &VarMap<K, V> {
        self.inner.as_ref()
    }
}

impl<K, V> TrackedVarMap<VarMap<K, V>, K, V> {
    /// Creates a new [`TrackedVarMap`] from an empty [`VarMap`].
    #[must_use = "constructor"]
    pub(in crate::solve) fn new() -> Self {
        Self {
            inner: VarMap::new(),
            delta: Vec::new(),
            _marker: PhantomData,
        }
    }
}

impl<K, V> Default for TrackedVarMap<VarMap<K, V>, K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: AsMut<VarMap<K, V>>, K, V> From<M> for TrackedVarMap<M, K, V> {
    fn from(inner: M) -> Self {
        Self {
            inner,
            delta: Vec::new(),
            _marker: PhantomData,
        }
    }
}

impl<M, K, V> TrackedVarMap<M, K, V> {
    /// Returns the value assigned to a given variable.
    #[must_use = "getter"]
    pub fn get<'a>(&'a self, var: &'_ Var<K>) -> Option<&'a V>
    where
        M: AsRef<VarMap<K, V>>,
        K: Eq + Hash,
    {
        self.inner.as_ref().get(var)
    }

    /// Binds a value to a variable.
    ///
    /// This is equivalent to [`VarMap::bind`], but additionally adds the
    /// variable to [`Self::delta`].
    ///
    /// # Errors
    ///
    /// If the variable is already bound to a different value, an error is
    /// returned.
    pub fn bind(&mut self, var: Var<K>, value: V) -> Result<(), BindError<K, V>>
    where
        M: AsMut<VarMap<K, V>>,
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.inner.as_mut().bind(var.clone(), value)?;
        self.delta.push(var.into_key());
        Ok(())
    }

    /// Consumes the list of variables that have been bound using
    /// [`Self::bind`].
    #[must_use = "returns delta since last call to this method"]
    pub fn consume_delta(&mut self) -> Vec<K> {
        std::mem::take(&mut self.delta)
    }
}
