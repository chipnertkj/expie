use std::hash::Hash;

use crate::{Tolerance, Var, solve::seed::SeededSystem};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[error("undetermined variable `{target:?}`")]
pub struct UndeterminedError<K> {
    pub target: Var<K>,
    pub eqs: Vec<usize>,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("encountered leftover constraints")]
pub enum ClassifyError<K> {
    #[error("solver is stalled by undetermined variables")]
    Stalled {
        undetermined: Vec<UndeterminedError<K>>,
    },
}

impl<K, V> SeededSystem<K, V> {
    pub(in crate::solve) fn classify(
        &self,
        _tolerance: Tolerance<V>,
    ) -> Result<(), ClassifyError<K>>
    where
        K: Eq + Hash + Clone + Ord,
    {
        let mut undetermined: Vec<_> = self
            .watching
            .keys()
            .filter(|k| self.var_map.get_raw(k).is_none())
            .map(|key| {
                let mut eqs: Vec<_> = self
                    .watching
                    .watches(key)
                    .iter()
                    .map(|w| self.watch_to_eq_ix(w))
                    .collect();
                eqs.sort_unstable();
                eqs.dedup();
                UndeterminedError {
                    target: Var(key.clone()),
                    eqs,
                }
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
