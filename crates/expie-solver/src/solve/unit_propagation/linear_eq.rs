use std::{
    collections::HashMap,
    hash::Hash,
    ops::{AddAssign, SubAssign},
};

use num_traits::real::Real;

use crate::{
    LinearEq, LinearEqTerm, Tolerance,
    solve::{
        AlreadyBoundError, VarMap,
        seed::{SeededLinearEq, SeededSystem},
        unit_propagation::UnitPropagation,
    },
};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearEqPropagationError<K, V> {
    #[error("constraint `{eq_index}` provides conflicting information")]
    AlreadyBound {
        source: AlreadyBoundError<K, V>,
        eq_index: usize,
    },
    #[error("constraint `{eq_index}` is unsatisfied")]
    Unsatisfied {
        eq_index: usize,
        // expected to be 0
        residual: V,
    },
}

impl<'s, K, V> UnitPropagation<'s, K, V> {
    pub(in crate::solve::unit_propagation) fn propagate_linear_eq(
        &mut self,
        linear_eq: &'s SeededLinearEq<K, V>,
    ) -> Result<(), LinearEqPropagationError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real + SubAssign + AddAssign,
    {
        let SeededLinearEq {
            linear_eq,
            eq_index,
        } = linear_eq;
        let eq_index = *eq_index;

        // Reduce known terms into the residual.
        let reduced = linear_eq.reduce(self.tracked_map.as_ref(), self.tolerance);

        // Propagate based on unknowns left.
        let mut unknowns = reduced.unknowns.iter();
        match unknowns.next() {
            None => {
                // An equation with no unknowns is either perfectly satisfied or
                // inconsistent.
            }
            Some(term) => {
                if unknowns.next().is_some() {
                    // With multiple unknowns, the equation alone does not
                    // uniquely determine any variable.
                    // Wait until other propagations reduce it further.
                } else {
                    // After reduction, all remaining terms correspond to
                    // unbound variables.
                    // If exactly one remains, the equation uniquely determines
                    // its value, i.e. a one-unknown equation can be solved by
                    // directly binding that unknown.
                    let value = reduced.residual / term.coeff;
                    self.tracked_map
                        .bind(term.target.clone(), value)
                        .map_err(|source| LinearEqPropagationError::AlreadyBound {
                            source,
                            eq_index,
                        })?;
                }
            }
        }
        Ok(())
    }
}

impl<K, V> SeededSystem<K, V> {
    pub(in crate::solve::unit_propagation) fn verify_linears(
        &self,
        tolerance: Tolerance<V>,
    ) -> Result<(), LinearEqPropagationError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real + SubAssign + AddAssign,
    {
        for SeededLinearEq {
            linear_eq,
            eq_index,
        } in &self.linear_eqs
        {
            let reduced = linear_eq.reduce(self.var_map.as_ref(), tolerance);
            if !reduced.unknowns.is_empty() {
                continue;
            }

            if !tolerance.check_residual_eq(V::zero(), reduced.residual) {
                return Err(LinearEqPropagationError::Unsatisfied {
                    eq_index: *eq_index,
                    residual: reduced.residual,
                });
            }
        }
        Ok(())
    }
}

struct ReducedLinearEq<K, V> {
    residual: V,
    unknowns: Vec<LinearEqTerm<K, V>>,
}

impl<'s, K, V> LinearEq<K, V> {
    fn reduce(&self, var_map: &'s VarMap<K, V>, tolerance: Tolerance<V>) -> ReducedLinearEq<K, V>
    where
        K: Eq + Hash + Clone,
        V: Real + SubAssign + AddAssign,
    {
        let mut residual = self.const_term;
        // Layout eqs almost never have like terms, so seed-precombine as an
        // optimization pays cost for nothing (measured perf regression).
        // This is fine.
        let mut coefficients = HashMap::new();
        // Fold known terms into the residual.
        self.terms().for_each(|t| match var_map.get(&t.target) {
            Some(v) => residual -= t.coeff * (*v),
            None => {
                coefficients
                    .entry(t.target.clone())
                    .and_modify(|coeff| *coeff += t.coeff)
                    .or_insert(t.coeff);
            }
        });
        // Filter out unknowns with below-tolerance coefficients.
        // This prevents stalling on irrelevant coefficients that might've been
        // introduced by floating-point error.
        let unknowns = coefficients
            .into_iter()
            .filter_map(|(target, coeff)| {
                tolerance
                    .is_coeff_relevant(coeff)
                    .then(|| LinearEqTerm { target, coeff })
            })
            .collect();
        // Return the reduced linear equation.
        ReducedLinearEq { residual, unknowns }
    }
}
