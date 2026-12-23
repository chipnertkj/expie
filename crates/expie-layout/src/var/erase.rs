//! Lifetime-erase layout keys inside solver errors.

use expie_solver::{
    Undetermined,
    error::{
        BindError, ClassifyError, ForwardPropagateError, PropagateError, SeedError, SolveError,
    },
};

use crate::{ErasedLayoutVar, LayoutVar, primitive::Float};

/// Erase [`LayoutVar`] lifetimes from a solver error payload.
pub(crate) trait EraseLayoutKeys {
    /// Payload after node lifetimes are erased.
    type Erased;
    /// Consume `self` and erase layout variable lifetimes.
    fn erased(self) -> Self::Erased;
}

impl EraseLayoutKeys for BindError<LayoutVar<'_>, Float> {
    type Erased = BindError<ErasedLayoutVar, Float>;

    fn erased(self) -> Self::Erased {
        BindError {
            target: self.target.erased(),
            has: self.has,
            tried: self.tried,
            origin: self.origin,
        }
    }
}

impl EraseLayoutKeys for SeedError<LayoutVar<'_>, Float> {
    type Erased = SeedError<ErasedLayoutVar, Float>;

    fn erased(self) -> Self::Erased {
        match self {
            Self::AlreadyBound { source, eq_index } => Self::Erased::AlreadyBound {
                source: source.erased(),
                eq_index,
            },
        }
    }
}

impl EraseLayoutKeys for ForwardPropagateError<LayoutVar<'_>, Float> {
    type Erased = ForwardPropagateError<ErasedLayoutVar, Float>;

    fn erased(self) -> Self::Erased {
        match self {
            Self::Inconsistent { source, eq_index } => Self::Erased::Inconsistent {
                source: source.erased(),
                eq_index,
            },
        }
    }
}

impl EraseLayoutKeys for PropagateError<LayoutVar<'_>, Float> {
    type Erased = PropagateError<ErasedLayoutVar, Float>;

    fn erased(self) -> Self::Erased {
        match self {
            Self::Linear(err) => Self::Erased::Linear(err),
            Self::Forward(err) => Self::Erased::Forward(err.erased()),
        }
    }
}

impl EraseLayoutKeys for Undetermined<LayoutVar<'_>> {
    type Erased = Undetermined<ErasedLayoutVar>;

    fn erased(self) -> Self::Erased {
        Undetermined {
            target: self.target.erased(),
            eqs: self.eqs,
        }
    }
}

impl EraseLayoutKeys for ClassifyError<LayoutVar<'_>> {
    type Erased = ClassifyError<ErasedLayoutVar>;

    fn erased(self) -> Self::Erased {
        match self {
            Self::Stalled { undetermined } => Self::Erased::Stalled {
                undetermined: undetermined
                    .into_iter()
                    .map(EraseLayoutKeys::erased)
                    .collect(),
            },
        }
    }
}

impl EraseLayoutKeys for SolveError<LayoutVar<'_>, Float> {
    type Erased = SolveError<ErasedLayoutVar, Float>;

    fn erased(self) -> Self::Erased {
        match self {
            Self::Seed(err) => Self::Erased::Seed(err.erased()),
            Self::Propagate(err) => Self::Erased::Propagate(err.erased()),
            Self::Classify(err) => Self::Erased::Classify(err.erased()),
        }
    }
}
