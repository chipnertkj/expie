//! Private scoped slot types.

/// A layout variable slot type for implementation-defined private local
/// variables.
#[derive(Debug, Clone, Copy, Eq)]
pub struct LocalSlot {
    /// Unique identity for the slot.
    identity: usize,
    /// Human-readable diagnostic hint.
    /// Excluded from [`PartialEq`], [`Hash`] and [`Ord`].
    hint: &'static str,
}

impl LocalSlot {
    /// Create a new local slot with a given serial number and hint.
    #[must_use = "constructor"]
    pub const fn new(identity: usize, hint: &'static str) -> Self {
        Self { identity, hint }
    }

    /// Get the human-readable diagnostic hint.
    #[must_use = "getter"]
    pub const fn hint(self) -> &'static str {
        self.hint
    }

    /// Get the unique identity of the slot.
    #[must_use = "getter"]
    pub(in crate::var) const fn identity(self) -> usize {
        self.identity
    }
}

/// Must match [`std::hash::Hash`] / [`Ord`] impls.
impl PartialEq for LocalSlot {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
    }
}

/// Must match [`PartialEq`] impl.
impl std::hash::Hash for LocalSlot {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.identity.hash(state);
    }
}

/// Must match [`PartialEq`] impl.
impl Ord for LocalSlot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.identity.cmp(&other.identity)
    }
}

/// Must match [`Ord`] impl.
impl PartialOrd for LocalSlot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests {
    use crate::LocalSlot;

    /// [`PartialEq`], [`Hash`], and [`Ord`] must agree on `serial` only.
    #[test]
    fn test_local_slot_impls() {
        use std::{
            cmp::Ordering,
            hash::{BuildHasher, RandomState},
        };
        let slot1 = LocalSlot {
            identity: 1,
            hint: "test",
        };
        let slot2 = LocalSlot {
            identity: 1,
            hint: "different hint",
        };
        let slot3 = LocalSlot {
            identity: 2,
            hint: "not equal",
        };
        assert_eq!(slot1, slot2);
        assert_ne!(slot1, slot3);
        let hasher = RandomState::new();
        assert_eq!(hasher.hash_one(slot1), hasher.hash_one(slot2));
        assert_ne!(hasher.hash_one(slot1), hasher.hash_one(slot3));
        assert_eq!(slot1.cmp(&slot2), Ordering::Equal);
        assert_eq!(slot1.cmp(&slot3), Ordering::Less);
    }
}
