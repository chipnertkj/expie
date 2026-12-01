//! Geometric primitives for reasoning about the layout of terms on a 2D plane.
//!
//! The primitives assume a Cartesian coordinate system.

use std::collections::HashMap;

use expie_elab::NodeId;

/// Axis-aligned offset primitive.
/// Represents a position relative to an arbitrary origin point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Offset<T> {
    /// Offset from an origin point along the horizontal axis.
    pub horizontal: T,
    /// Offset from an origin point along the vertical axis.
    pub vertical: T,
}

/// Axis-aligned size primitive.
/// Represents an area relative to an arbitrary origin point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AaSize<T> {
    /// Length across the horizontal axis, measured from an origin point.
    pub width: T,
    /// Length across the vertical axis, measured from an origin point.
    pub height: T,
}

/// Axis-aligned bounding box primitive.
///
/// Main axes of `position` and `size` are assumed to be the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Aabb<T> {
    /// Positional offset from a local origin point.
    /// Represents the origin point of the bounding box.
    pub origin: Offset<T>,
    /// Size of the bounding box, relative to its origin.
    pub size: AaSize<T>,
}

/// Represents the finalized set of [`Aabb`]s, associated with [`NodeId`]s, laid
/// out on a 2D plane.
#[derive(Debug, Clone, derive_more::From, derive_more::Into)]
pub struct Layout<'id, T> {
    /// Inner mapping of [`NodeId`]s to [`Aabb`]s.
    map: HashMap<NodeId<'id>, Aabb<T>>,
}

impl<'id, T> Layout<'id, T> {
    /// Get the [`Aabb`] for a given [`NodeId`].
    #[must_use = "getter"]
    pub fn get(&self, node_id: &NodeId<'id>) -> Option<&Aabb<T>> {
        self.map.get(node_id)
    }

    /// Iterate over the [`NodeId`]s and [`Aabb`]s pairs present in the layout.
    #[must_use = "iterator"]
    pub fn iter(&self) -> impl Iterator<Item = (&NodeId<'id>, &Aabb<T>)> + '_ {
        self.map.iter()
    }
}
