use std::{
    collections::HashSet,
    hash::{Hash, RandomState},
};

use delegate_match::delegate_match;

use crate::{
    AbsDiff, Constraint, ForwardConstraint, LinearEq, LinearEqTerm, Max, Min, Seed, System, Var,
    solve::{AlreadyBoundError, VarMap},
};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("unable to seed system")]
pub enum SeedError<K, V> {
    #[error("constraint `{constraint_index}` provides conflicting information")]
    AlreadyBound {
        source: AlreadyBoundError<K, V>,
        constraint_index: usize,
    },
}

type SeedResult<T, K, V> = Result<T, SeedError<K, V>>;

pub(in crate::solve) struct SeededSystem<K, V, S> {
    pub(in crate::solve) var_map: VarMap<K, V, S>,
    pub(in crate::solve) linear_eqs: Vec<LinearEq<K, V>>,
    pub(in crate::solve) forward_constraints: Vec<ForwardConstraint<K, V>>,
    pub(in crate::solve) mentioned_vars: HashSet<Var<K>>,
}

impl<K, V> System<K, V> {
    #[must_use = "constructor, performs solver seeding"]
    pub(in crate::solve) fn seed(&self) -> SeedResult<SeededSystem<K, V, RandomState>, K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        SeededSystem::from_constraints(self.constraints())
    }
}

impl<K, V> SeededSystem<K, V, RandomState> {
    #[must_use = "constructor"]
    fn new() -> Self {
        Self {
            var_map: VarMap::new(),
            linear_eqs: Vec::new(),
            forward_constraints: Vec::new(),
            mentioned_vars: HashSet::new(),
        }
    }

    fn mention(&mut self, var: &Var<K>) -> &mut Self
    where
        K: Eq + Hash + Clone,
    {
        self.mentioned_vars.insert(var.clone());
        self
    }

    fn mention_all<'a>(&mut self, vars: impl IntoIterator<Item = &'a Var<K>>) -> &mut Self
    where
        K: 'a + Eq + Hash + Clone,
    {
        vars.into_iter().for_each(|var| {
            self.mention(var);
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

    fn push_linear_eq(&mut self, linear_eq: &LinearEq<K, V>) -> &mut Self
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.linear_eqs.push(linear_eq.clone());
        self
    }

    fn push_forward_constraint<I>(&mut self, forward_constraint: &I) -> &mut Self
    where
        K: Eq + Hash + Clone,
        I: Into<ForwardConstraint<K, V>> + Clone,
    {
        let fc = forward_constraint.clone().into();
        self.forward_constraints.push(fc);
        self
    }
}

impl<K, V> SeededSystem<K, V, RandomState> {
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
        constraint_index: usize,
    ) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        delegate_match!(match constraint {
            Constraint::Seed(assign) => self.seed_value(assign, constraint_index),
            Constraint::{
                LinearEq: seed_linear_eq,
                AbsDiff: seed_abs_diff,
                Min: seed_min,
                Max: seed_max,
            }(c) => Ok(self.$assoc_ts(c))
        })
    }

    fn seed_value(&mut self, seed: &Seed<K, V>, constraint_index: usize) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let Seed { target, value } = seed;
        self.mention(target)
            .bind(target, value)
            .map_err(|source| SeedError::AlreadyBound {
                source,
                constraint_index,
            })?;
        Ok(())
    }

    fn seed_linear_eq(&mut self, linear_eq: &LinearEq<K, V>)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.mention_all(linear_eq.terms().map(|LinearEqTerm { target, .. }| target))
            .push_linear_eq(linear_eq);
    }

    fn seed_abs_diff(&mut self, abs_diff: &AbsDiff<K, V>)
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
        self.mention_all([target, lhs, rhs])
            .push_forward_constraint(abs_diff);
    }

    fn seed_min(&mut self, min: &Min<K>)
    where
        K: Eq + Hash + Clone,
    {
        let Min { target, lhs, rhs } = min;
        self.mention_all([target, lhs, rhs])
            .push_forward_constraint(min);
    }

    fn seed_max(&mut self, max: &Max<K>)
    where
        K: Eq + Hash + Clone,
    {
        let Max { target, lhs, rhs } = max;
        self.mention_all([target, lhs, rhs])
            .push_forward_constraint(max);
    }
}

impl<K, V> Default for SeededSystem<K, V, RandomState> {
    fn default() -> Self {
        Self::new()
    }
}
