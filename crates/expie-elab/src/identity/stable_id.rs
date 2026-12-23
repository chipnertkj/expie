//! Identity that stays the same between passes.

use std::hash::{DefaultHasher, Hash, Hasher as _};

/// Identity of a node, which stays the same between passes.
///
/// It is a hash of the path that leads from the main root to the [`Place`] of
/// the node.
#[derive(Clone, Copy, derive_more::Debug, PartialEq, Eq, Hash)]
#[debug("stable:{_0:016x}")]
pub struct StableId(u64);

impl StableId {
    /// Extend the path with a number.
    const fn number(self, number: usize) -> Self {
        let Self(path) = self;
        // PERF: Every child in a tuple needs this, so it uses the finalizer of
        // SplitMix64, which is only a few multiplications.
        let mut hash = path.rotate_left(5) ^ (number as u64).wrapping_add(1);
        hash = hash.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        hash = (hash ^ (hash >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        hash = (hash ^ (hash >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self(hash ^ (hash >> 31))
    }

    /// Extend the path with a key.
    fn key(self, key: impl Hash) -> Self {
        let Self(path) = self;
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        key.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// Place in a [`Hierarchy`] where nodes are registered.
///
/// Nodes registered at the same place in different passes represent the same
/// entity, and have the same [`StableId`].
///
/// A place is described relative to the place of the surrounding node. Siblings
/// are told apart by their position, their index in a collection, or a key. A
/// node that wraps a single child shares its place with the child.
///
/// [`Hierarchy`]: crate::Hierarchy
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The path up to the innermost tuple position, collection or key.
    path: StableId,
    /// Index of an item in the collection at [`Self::path`], followed by the
    /// length of the collection.
    item: Option<(usize, usize)>,
}

impl Place {
    /// The place of the main root.
    ///
    /// When a pass registers several roots, they are siblings within this
    /// place.
    pub const MAIN_ROOT: Self = Self::new(StableId(0));

    /// Create the place at the end of `path`.
    const fn new(path: StableId) -> Self {
        Self { path, item: None }
    }

    /// Get the place identified by `key` in the whole hierarchy.
    #[must_use = "constructor"]
    pub fn global(key: impl Hash) -> Self {
        // The number separates global keys from keys used by roots.
        Self::new(Self::MAIN_ROOT.path.number(usize::MAX).key(key))
    }

    /// Get the identity of nodes registered at this place.
    #[must_use = "getter"]
    pub const fn id(self) -> StableId {
        match self.item {
            Some((index, len)) => self.path.number(len).number(index),
            None => self.path,
        }
    }

    /// Get the place of the child at a fixed `position`.
    ///
    /// A node with several children gives each of them a different position.
    #[must_use = "getter"]
    pub const fn child(self, position: usize) -> Self {
        Self::new(self.id().number(position))
    }

    /// Get the place of the item at `index` in a collection with `len` items.
    ///
    /// The identities of all items change along with the length of the
    /// collection.
    #[must_use = "getter"]
    pub const fn item(self, index: usize, len: usize) -> Self {
        Self {
            path: self.id(),
            item: Some((index, len)),
        }
    }

    /// Get the place of the child identified by `key`.
    ///
    /// The key replaces the index of an item, so the item keeps its identity
    /// anywhere in the collection.
    #[must_use = "getter"]
    pub fn keyed(self, key: impl Hash) -> Self {
        Self::new(self.path.key(key))
    }
}
