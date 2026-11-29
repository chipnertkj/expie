use std::hash::Hash;

use crate::{Var, solve::seed::SeededSystem};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[error("undetermined variable `{target:?}`")]
pub struct Undetermined<K> {
    pub target: Var<K>,
    pub eqs: Vec<usize>,
}

impl<K> Undetermined<K> {
    pub fn new(target: impl Into<Var<K>>, eqs: impl IntoIterator<Item = usize>) -> Self {
        let target = target.into();
        let eqs = eqs.into_iter().collect();
        Self { target, eqs }
    }
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("encountered leftover constraints")]
pub enum ClassifyError<K> {
    #[error("solver is stalled by undetermined variables")]
    Stalled { undetermined: Vec<Undetermined<K>> },
}

impl<K, V> SeededSystem<K, V> {
    fn associated_eqs(&self, key: &K) -> Vec<usize>
    where
        K: Eq + Hash + Clone,
    {
        let mut eqs: Vec<_> = self
            .watching
            .watches(key)
            .iter()
            .map(|w| self.watch_to_eq_ix(w))
            .collect();
        eqs.sort_unstable();
        eqs.dedup();
        eqs
    }

    pub(in crate::solve) fn classify(&self) -> Result<(), ClassifyError<K>>
    where
        K: Hash + Clone + Ord,
    {
        let mut undetermined: Vec<_> = self
            .watching
            .keys()
            .filter(|k| self.var_map.get_raw(k).is_none())
            .map(|k| Undetermined {
                target: Var(k.clone()),
                eqs: self.associated_eqs(k),
            })
            .collect();

        if undetermined.is_empty() {
            Ok(())
        } else {
            undetermined.sort_unstable();
            Err(ClassifyError::Stalled { undetermined })
        }
    }
}
