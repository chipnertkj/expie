//! Constraints that provide known values.

use num_traits::{Zero, real::Real};

use crate::{Constraint, Tolerance};

/// Seed provenance refers to the source of information when seeding information
/// into the system.
///
/// A source of information can either be authorative or computed.
///
/// Authorative sources are ones we know are absolutely correct, down to
/// floating-point error. Computed sources are assumed to be correct within a
/// given [`Tolerance`].
///
/// [`Tolerance`]: crate::Tolerance
///
/// More specifically, all binds made to a variable using a computed source go
/// through a tolerance check against [`Tolerance::residual`]. A bind that
/// passes this check is ignored. Otherwise, seeding a [`Seed`] constraint
/// returns an error.
///
/// In the case of authorative sources, the value check is a direct equality
/// check (it is strict).
///
/// [`Tolerance::residual`]: crate::Tolerance::residual
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeedProvenance {
    /// A source of information that is known to be absolutely correct, down to
    /// floating-point error.
    Authorative,
    /// A source of information that is assumed to be correct within a given
    /// [`Tolerance`]. This should be used for values computed through
    /// floating-point arithmetic.
    ///
    /// [`Tolerance`]: crate::Tolerance
    Computed,
}

impl SeedProvenance {
    /// Whether a seed of this provenance may assign `value` to a variable that
    /// is already bound to `has`.
    #[must_use = "result of comparison"]
    pub fn agrees<V: Real>(self, value: V, has: V, tolerance: Tolerance<V>) -> bool {
        match self {
            Self::Authorative => value == has,
            Self::Computed => tolerance.eq_residual(value, has),
        }
    }
}

/// A [`Constraint`] that assigns a fixed `value` to the `target` variable.
///
/// Applying such a constraint "seeds" the system with input data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Seed<K, V> {
    /// The variable to seed.
    pub target: K,
    /// A known value.
    pub value: V,
    /// The provenance of the seed.
    pub provenance: SeedProvenance,
}

impl<K, V> Seed<K, V> {
    /// Creates a new [`Seed`] constraint with a specified provenance.
    #[must_use = "constructor"]
    pub const fn new(target: K, value: V, provenance: SeedProvenance) -> Self {
        Self {
            target,
            value,
            provenance,
        }
    }

    /// Creates a new [`Seed`] constraint with a value of 0.
    /// Since the value is explicitly set to 0, the provenance is assumed to be
    /// authorative.
    #[must_use = "constructor"]
    pub fn zero(target: K) -> Self
    where
        V: Zero,
    {
        Self::new(target, V::zero(), SeedProvenance::Authorative)
    }

    /// Creates a new [`Seed`] constraint with authorative [`SeedProvenance`].
    #[must_use = "constructor"]
    pub const fn authorative(target: K, value: V) -> Self {
        Self::new(target, value, SeedProvenance::Authorative)
    }

    /// Creates a new [`Seed`] constraint with computed [`SeedProvenance`].
    #[must_use = "constructor"]
    pub const fn computed(target: K, value: V) -> Self {
        Self::new(target, value, SeedProvenance::Computed)
    }

    /// Wrap `Self` into a [`Constraint`].
    #[must_use = "constructor"]
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
    }
}
