//! Floating-point error tolerance configuration.

use num_traits::{Zero, real::Real};

/// Tolerance configuration used when solving a [`System`].
///
/// Tolerance checks are necessary for ensuring that it is possible to find a
/// solution while managing floating-point arithmetic error accumulation.
///
/// Recommended tolerance values are provided for [`f32`] and [`f64`].
/// See [`Tolerance::recommended`].
///
/// For real number types that do not suffer from floating-point error, see
/// [`Tolerance::zero`].
///
/// [`System`]: crate::System
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tolerance<V> {
    /// Residuals below this value are treated as zero.
    pub residual: V,
    /// Coefficients below this value are treated as zero.
    pub coeff: V,
}

impl<V: Real> Tolerance<V> {
    /// Creates a tolerance configuration with zero values for both the
    /// residual and coefficient.
    ///
    /// Note that this really should not be used, except when working with a
    /// real number type that doesn't suffer from error propagation due to
    /// floating-point arithmetic.
    #[must_use = "constructor"]
    pub fn zero() -> Self
    where
        V: Zero,
    {
        let residual = V::zero();
        let coeff = V::zero();
        Self { residual, coeff }
    }

    /// If `|residual - expected| <= self.residual`, then the equality holds
    /// within tolerance.
    #[must_use = "result of tolerance-aware comparison"]
    pub fn check_residual_eq(&self, expected: V, residual: V) -> bool {
        (residual - expected).abs() <= self.residual
    }

    /// If `|coeff - expected| <= self.coeff`, then the equality holds
    /// within tolerance.
    #[must_use = "result of tolerance-aware comparison"]
    pub fn check_coeff_eq(&self, expected: V, coeff: V) -> bool {
        (coeff - expected).abs() <= self.coeff
    }

    /// If `|residual| > self.residual`, then the residual is relevant.
    #[must_use = "result of tolerance-aware comparison"]
    pub fn is_residual_relevant(&self, residual: V) -> bool {
        residual.abs() > self.residual
    }

    /// If `|coeff| > self.coeff`, then the coefficient is relevant.
    #[must_use = "result of tolerance-aware comparison"]
    pub fn is_coeff_relevant(&self, coeff: V) -> bool {
        coeff.abs() > self.coeff
    }

    /// If `residual` is within tolerance, return `residual`. Otherwise, return
    /// zero.
    #[must_use = "fn has no side effects"]
    pub fn residual_or_zero(&self, residual: V) -> V {
        if self.is_residual_relevant(residual) {
            residual
        } else {
            V::zero()
        }
    }

    /// If `coeff` is within tolerance, return `coeff`. Otherwise, return zero.
    #[must_use = "fn has no side effects"]
    pub fn coeff_or_zero(&self, coeff: V) -> V {
        if self.is_coeff_relevant(coeff) {
            coeff
        } else {
            V::zero()
        }
    }
}

/// Implement [`Tolerance`] baseline defaults for a type.
macro_rules! impl_tolerance {
    (for $ty:ty { residual: $residual:expr, coeff: $coeff:expr }) => {
        impl Tolerance<$ty> {
            /// The recommended tolerance value for residual values.
            pub const DEFAULT_RESIDUAL: $ty = $residual;
            /// The recommended tolerance value for coefficient values.
            pub const DEFAULT_COEFF: $ty = $coeff;

            #[doc = concat!("Create a new tolerance configuration for [`", stringify!($ty), "`] values")]
            /// based on recommended baseline tolerances.
            #[must_use = "constructor"]
            pub const fn recommended() -> Self {
                Self {
                    residual: Self::DEFAULT_RESIDUAL,
                    coeff: Self::DEFAULT_COEFF,
                }
            }
        }

        impl Default for Tolerance<$ty> {
            fn default() -> Self {
                Self::recommended()
            }
        }
    };
}

impl_tolerance!(for f32 { residual: 1e-4, coeff: 1e-6 });
impl_tolerance!(for f64 { residual: 1e-6, coeff: 1e-12 });
