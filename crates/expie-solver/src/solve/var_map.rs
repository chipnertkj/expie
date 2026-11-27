use std::{
    collections::{HashMap, hash_map::RandomState},
    hash::{BuildHasher, Hash},
};

use crate::Var;

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("variable `{target:?}` is already bound to `{has}`, tried binding to `{tried}`")]
pub struct AlreadyBoundError<K, V> {
    pub target: Var<K>,
    pub has: V,
    pub tried: V,
}

pub(in crate::solve) struct VarMap<K, V, S = RandomState> {
    inner: HashMap<Var<K>, V, S>,
}

impl<K, V> VarMap<K, V, RandomState> {
    pub(in crate::solve) fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }
}

impl<K, V> Default for VarMap<K, V, RandomState> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V, S> VarMap<K, V, S> {
    pub fn get<'a>(&'a self, var: &'_ Var<K>) -> Option<&'a V>
    where
        K: Eq + Hash,
        S: BuildHasher,
    {
        self.inner.get(var)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Var<K>, &V)> {
        self.inner.iter()
    }

    pub fn bind(&mut self, var: Var<K>, value: V) -> Result<(), AlreadyBoundError<K, V>>
    where
        K: Eq + Hash,
        S: BuildHasher,
        V: Clone,
    {
        if let Some(existing) = self.get(&var) {
            Err(AlreadyBoundError {
                target: var,
                has: existing.clone(),
                tried: value,
            })
        } else {
            self.inner.insert(var, value);
            Ok(())
        }
    }
}

impl<K, V, S> IntoIterator for VarMap<K, V, S> {
    type Item = (Var<K>, V);
    type IntoIter = std::collections::hash_map::IntoIter<Var<K>, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}
