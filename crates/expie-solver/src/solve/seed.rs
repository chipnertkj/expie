use std::{collections::HashMap, hash::Hash};

use delegate_match::delegate_match;

use crate::{
    AbsDiff, Constraint, ForwardEq, LinearEq, LinearEqTerm, Max, Min, Seed, System, Var,
    solve::{AlreadyBoundError, Solution, VarMap},
};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("unable to seed system")]
pub enum SeedError<K, V> {
    #[error("constraint `{eq_index}` provides conflicting information")]
    AlreadyBound {
        source: AlreadyBoundError<K, V>,
        eq_index: usize,
    },
}

type SeedResult<T, K, V> = Result<T, SeedError<K, V>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::solve) enum EqWatchIndex {
    Linear(usize),
    Forward(usize),
}

pub(in crate::solve) struct WatchMap<K> {
    inner: HashMap<K, Vec<EqWatchIndex>>,
}

impl<K> WatchMap<K> {
    fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }

    fn mention(&mut self, var: &Var<K>, index: EqWatchIndex)
    where
        K: Eq + Hash + Clone,
    {
        // Note we don't perform deduplication.
        self.inner
            .entry(var.key().clone())
            .and_modify(|indices| indices.push(index))
            .or_insert_with(|| vec![index]);
    }

    pub(in crate::solve) fn watches(&self, var: &K) -> &[EqWatchIndex]
    where
        K: Eq + Hash + Clone,
    {
        self.inner.get(var).map(Vec::as_slice).unwrap_or_default()
    }

    pub(in crate::solve) fn keys(&self) -> impl Iterator<Item = &K> {
        self.inner.keys()
    }
}

pub(in crate::solve) struct SeededSystem<K, V> {
    pub(in crate::solve) var_map: VarMap<K, V>,
    pub(in crate::solve) watching: WatchMap<K>,
    pub(in crate::solve) linear_eqs: Vec<SeededLinearEq<K, V>>,
    pub(in crate::solve) forward_eqs: Vec<SeededForwardEq<K, V>>,
}

// PERF: Wake-time `reduce` rebuilds coefficients each pass. If this shows
// up in profiling, consider keeping residual and unknowns here and update on
// bind instead.
pub(in crate::solve) struct SeededLinearEq<K, V> {
    pub(in crate::solve) linear_eq: LinearEq<K, V>,
    pub(in crate::solve) eq_index: usize,
}

pub(in crate::solve) struct SeededForwardEq<K, V> {
    pub(in crate::solve) forward_eq: ForwardEq<K, V>,
    pub(in crate::solve) eq_index: usize,
}

impl<K, V> System<K, V> {
    #[must_use = "constructor, performs solver seeding"]
    pub(in crate::solve) fn seed(&self) -> SeedResult<SeededSystem<K, V>, K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        SeededSystem::from_constraints(self.constraints())
    }
}

impl<K, V> SeededSystem<K, V> {
    #[must_use = "constructor"]
    fn new() -> Self {
        Self {
            var_map: VarMap::new(),
            linear_eqs: Vec::new(),
            forward_eqs: Vec::new(),
            watching: WatchMap::new(),
        }
    }

    pub(in crate::solve) fn finish(self) -> Solution<K, V> {
        let var_map = self.var_map;
        Solution { var_map }
    }

    fn watch(&mut self, var: &Var<K>, index: EqWatchIndex) -> &mut Self
    where
        K: Eq + Hash + Clone,
    {
        self.watching.mention(var, index);
        self
    }

    fn watch_all<'a>(
        &mut self,
        vars: impl IntoIterator<Item = &'a Var<K>>,
        index: EqWatchIndex,
    ) -> &mut Self
    where
        K: 'a + Eq + Hash + Clone,
    {
        vars.into_iter().for_each(|var| {
            self.watch(var, index);
        });
        self
    }

    fn bind(&mut self, var: &Var<K>, value: &V) -> Result<&mut Self, AlreadyBoundError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.var_map.bind(var.clone(), value.clone()).map(|()| self)
    }

    fn push_linear_eq(&mut self, linear_eq: &LinearEq<K, V>, eq_index: usize) -> &mut Self
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.linear_eqs.push(SeededLinearEq {
            linear_eq: linear_eq.clone(),
            eq_index,
        });
        self
    }

    fn push_forward_eq<I>(&mut self, forward_eq: &I, eq_index: usize) -> &mut Self
    where
        K: Eq + Hash + Clone,
        I: Into<ForwardEq<K, V>> + Clone,
    {
        self.forward_eqs.push(SeededForwardEq {
            forward_eq: forward_eq.clone().into(),
            eq_index,
        });
        self
    }
}

impl<K, V> SeededSystem<K, V> {
    #[must_use = "constructor, performs solver seeding"]
    fn from_constraints<'a>(
        constraints: impl Iterator<Item = &'a Constraint<K, V>>,
    ) -> SeedResult<Self, K, V>
    where
        K: 'a + Eq + Hash + Clone,
        V: 'a + Clone,
    {
        let mut seeded = Self::new();
        constraints
            .enumerate()
            .try_for_each(|(i, c)| seeded.seed_constraint(c, i))?;
        Ok(seeded)
    }

    fn seed_constraint(
        &mut self,
        constraint: &Constraint<K, V>,
        eq_index: usize,
    ) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        delegate_match!(match constraint {
            Constraint::Seed(assign) => self.seed_value(assign, eq_index),
            Constraint::{
                LinearEq: seed_linear_eq,
                AbsDiff: seed_abs_diff,
                Min: seed_min,
                Max: seed_max,
            }(c) => Ok(self.$assoc_ts(c, eq_index))
        })
    }

    fn seed_value(&mut self, seed: &Seed<K, V>, eq_index: usize) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let Seed { target, value } = seed;
        self.bind(target, value)
            .map_err(|source| SeedError::AlreadyBound { source, eq_index })?;
        Ok(())
    }

    fn seed_linear_eq(&mut self, linear_eq: &LinearEq<K, V>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.watch_all(
            linear_eq.terms().map(|LinearEqTerm { target, .. }| target),
            EqWatchIndex::Linear(self.linear_eqs.len()),
        )
        .push_linear_eq(linear_eq, eq_index);
    }

    fn seed_abs_diff(&mut self, abs_diff: &AbsDiff<K, V>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let AbsDiff {
            target,
            lhs,
            rhs,
            coeff: _,
        } = abs_diff;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
        .push_forward_eq(abs_diff, eq_index);
    }

    fn seed_min(&mut self, min: &Min<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let Min { target, lhs, rhs } = min;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
        .push_forward_eq(min, eq_index);
    }

    fn seed_max(&mut self, max: &Max<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let Max { target, lhs, rhs } = max;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
        .push_forward_eq(max, eq_index);
    }
}

impl<K, V> Default for SeededSystem<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
