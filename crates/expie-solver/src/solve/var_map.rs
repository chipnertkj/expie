use std::{collections::HashMap, hash::Hash, marker::PhantomData};

use crate::Var;

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("variable `{target:?}` is already bound to `{has}`, tried binding to `{tried}`")]
pub struct AlreadyBoundError<K, V> {
    pub target: Var<K>,
    pub has: V,
    pub tried: V,
}

#[derive(Debug, Clone)]
pub(in crate::solve) struct VarMap<K, V> {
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
    pub const fn track(&mut self) -> TrackedVarMap<&mut Self, K, V> {
        TrackedVarMap {
            inner: self,
            delta: Vec::new(),
            _marker: PhantomData,
        }
    }

    pub fn get<'a>(&'a self, var: &'_ Var<K>) -> Option<&'a V>
    where
        K: Eq + Hash,
    {
        self.inner.get(var.key())
    }

    pub(crate) fn get_raw<'a>(&'a self, key: &'a K) -> Option<&'a V>
    where
        K: Eq + Hash,
    {
        self.inner.get(key)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.inner.iter()
    }

    pub fn bind(&mut self, var: Var<K>, value: V) -> Result<(), AlreadyBoundError<K, V>>
    where
        K: Eq + Hash,
        V: Clone,
    {
        if let Some(existing) = self.get(&var) {
            Err(AlreadyBoundError {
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

type VarMapPhantom<K, V> = PhantomData<(K, V)>;

pub(in crate::solve) struct TrackedVarMap<M, K, V> {
    inner: M,
    delta: Vec<K>,
    _marker: VarMapPhantom<K, V>,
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
    pub fn get<'a>(&'a self, var: &'_ Var<K>) -> Option<&'a V>
    where
        M: AsRef<VarMap<K, V>>,
        K: Eq + Hash,
    {
        self.inner.as_ref().get(var)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)>
    where
        M: AsRef<VarMap<K, V>>,
    {
        self.inner.as_ref().iter()
    }

    pub fn bind(&mut self, var: Var<K>, value: V) -> Result<(), AlreadyBoundError<K, V>>
    where
        M: AsMut<VarMap<K, V>>,
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.inner.as_mut().bind(var.clone(), value)?;
        self.delta.push(var.into_key());
        Ok(())
    }

    pub fn consume_delta(&mut self) -> Vec<K> {
        std::mem::take(&mut self.delta)
    }
}
