//! Geometric primitives for reasoning about the layout of terms on a 2D plane.
//!
//! The primitives assume a [Cartesian coordinate system].
//!
//! [Cartesian coordinate system]: https://en.wikipedia.org/wiki/Cartesian_coordinate_system

use std::collections::HashMap;

use expie_elab::NodeId;
use num_traits::Zero;

/// Implementation of common operations for a given primitive type.
macro_rules! impl_primitive {
    ([$($field:ident),* $(,)?] for $ty:ident<$gen_ty:ident>) => {
        impl<$gen_ty> $ty<$gen_ty> {
            /// Apply a mapping function to all fields of the primitive.
            /// This consumes the value of each field and maps it to a new value.
            pub fn map<R, F: FnMut($gen_ty) -> R>(self, mut f: F) -> $ty<R> {
                $ty {
                    $($field: f(self.$field),)*
                }
            }

            /// Merge two primitives, applying a mapping function to the fields.
            pub fn merge<R, O, F: FnMut($gen_ty, R) -> O>(self, other: $ty<R>, mut f: F) -> $ty<O> {
                $ty {
                    $($field: f(self.$field, other.$field),)*
                }
            }
        }

        impl<$gen_ty> $ty<Option<$gen_ty>> {
            /// Conditionally return the primitive if all fields are [`Some`].
            pub fn transpose(self) -> Option<$ty<$gen_ty>> {
                Some($ty { $($field: self.$field?),* })
            }
        }
    };
    // Forward the mapping function to all fields of the primitive.
    (@via [$($field:ident),* $(,)?] for $ty:ident<$gen_ty:ident>) => {
        impl<$gen_ty> $ty<$gen_ty> {
            /// Apply a mapping function to all fields of the primitive.
            /// This consumes the value of each field and maps it to a new value.
            pub fn map<R, F: FnMut($gen_ty) -> R>(self, mut f: F) -> $ty<R> {
                $ty {
                    $($field: self.$field.map(&mut f),)*
                }
            }

            /// Merge two primitives by applying a mapping function to the fields of both.
            pub fn merge<R, O, F: FnMut($gen_ty, R) -> O>(self, other: $ty<R>, mut f: F) -> $ty<O> {
                $ty {
                    $($field: self.$field.merge(other.$field, &mut f),)*
                }
            }
        }

        impl<$gen_ty> $ty<Option<$gen_ty>> {
            /// Conditionally return the primitive if all fields are [`Some`].
            pub fn transpose(self) -> Option<$ty<$gen_ty>> {
                Some($ty { $($field: self.$field.transpose()?),* })
            }
        }
    };
    // Implement `IntoIterator` for the primitive over specified fields.
    (@into_iter [$($($field:ident).+),*; $n:expr] for $ty:ident<$gen_ty:ident>) => {
        impl<$gen_ty> IntoIterator for $ty<$gen_ty> {
            type Item = $gen_ty;
            type IntoIter = std::array::IntoIter<$gen_ty, $n>;
            fn into_iter(self) -> std::array::IntoIter<$gen_ty, $n> {
                [$(self.$($field).+),*].into_iter()
            }
        }
    };
    // Implement Add, Sub and Zero for the primitive.
    (@math [$($field:ident),* $(,)?] for $ty:ident<$gen_ty:ident>) => {
        impl<$gen_ty> num_traits::Zero for $ty<$gen_ty>
        where
            $ty<$gen_ty>: std::ops::Add<Self, Output = Self>,
            $gen_ty: num_traits::Zero,
        {
            fn is_zero(&self) -> bool {
                $(self.$field.is_zero() &&)* true
            }
            fn zero() -> Self {
                Self { $($field: $gen_ty::zero(),)* }
            }
        }

        impl<$gen_ty> std::ops::Add<Self> for $ty<$gen_ty>
        where
            $gen_ty: std::ops::Add<$gen_ty, Output = $gen_ty>,
        {
            type Output = Self;
            fn add(self, other: Self) -> Self {
                self.merge(other, |a, b| a + b)
            }
        }

        impl<$gen_ty> std::ops::Sub<Self> for $ty<$gen_ty>
        where
            $gen_ty: std::ops::Sub<$gen_ty, Output = $gen_ty>,
        {
            type Output = Self;
            fn sub(self, other: Self) -> Self {
                self.merge(other, |a, b| a - b)
            }
        }
    };
}

/// Axis-aligned offset primitive.
/// Represents a position relative to an arbitrary origin point.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AaOffset<T> {
    /// Coordinate offset from an origin point along the horizontal axis.
    pub horizontal: T,
    /// Coordinate offset from an origin point along the vertical axis.
    pub vertical: T,
}

impl<T> From<AaSize<T>> for AaOffset<T> {
    fn from(size: AaSize<T>) -> Self {
        aa_offset(size.horizontal, size.vertical)
    }
}

/// Build a [`AaOffset`].
#[must_use = "constructor"]
pub const fn aa_offset<T>(horizontal: T, vertical: T) -> AaOffset<T> {
    AaOffset {
        horizontal,
        vertical,
    }
}

impl<T: Clone> AaOffset<T> {
    /// Build a [`AaOffset`] with uniform length for both horizontal and
    /// vertical axes.
    #[must_use = "constructor"]
    pub fn uniform(length: T) -> Self {
        aa_offset(length.clone(), length)
    }
}

impl_primitive!([horizontal, vertical] for AaOffset<T>);
impl_primitive!(@into_iter [horizontal, vertical; 2] for AaOffset<T>);
impl_primitive!(@math [horizontal, vertical] for AaOffset<T>);

/// Axis-aligned size primitive.
/// Represents an area relative to an arbitrary origin point.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AaSize<T> {
    /// Length across the horizontal axis, measured from an origin point.
    pub horizontal: T,
    /// Length across the vertical axis, measured from an origin point.
    pub vertical: T,
}

impl<T> From<AaOffset<T>> for AaSize<T> {
    fn from(offset: AaOffset<T>) -> Self {
        aa_size(offset.horizontal, offset.vertical)
    }
}

/// Build a [`AaSize`].
#[must_use = "constructor"]
pub const fn aa_size<T>(horizontal: T, vertical: T) -> AaSize<T> {
    AaSize {
        horizontal,
        vertical,
    }
}

impl<T: Clone> AaSize<T> {
    /// Build a [`AaSize`] with uniform length for both horizontal and vertical
    /// axes.
    #[must_use = "constructor"]
    pub fn uniform(length: T) -> Self {
        aa_size(length.clone(), length)
    }
}

impl_primitive!([horizontal, vertical] for AaSize<T>);
impl_primitive!(@into_iter [horizontal, vertical; 2] for AaSize<T>);
impl_primitive!(@math [horizontal, vertical] for AaSize<T>);

/// Axis-aligned bounding box primitive.
///
/// Main axes of `origin` and `size` are assumed to be the same between the two.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aabb<T> {
    /// Positional offset from a local origin point.
    /// Represents the origin point of the bounding box.
    pub origin: AaOffset<T>,
    /// Size of the bounding box, relative to its origin.
    pub size: AaSize<T>,
}

impl<T> Aabb<T> {
    /// Build a [`Aabb`] from a given origin and size.
    #[must_use = "constructor"]
    pub const fn from_parts(origin: AaOffset<T>, size: AaSize<T>) -> Self {
        Self { origin, size }
    }

    /// Build a [`Aabb`] with zero origin and size.
    #[must_use = "constructor"]
    pub fn zero() -> Self
    where
        T: Zero,
    {
        Self {
            origin: AaOffset::zero(),
            size: AaSize::zero(),
        }
    }
}

/// Build a [`Aabb`] from its raw components.
#[must_use = "constructor"]
pub const fn aabb<T>(hpos: T, vpos: T, hsize: T, vsize: T) -> Aabb<T> {
    Aabb::from_parts(aa_offset(hpos, vpos), aa_size(hsize, vsize))
}

impl_primitive!(@via [origin, size] for Aabb<T>);
impl_primitive!(@into_iter [
    origin.horizontal, origin.vertical,
    size.horizontal, size.vertical;
    4
] for Aabb<T>);

/// Axis-aligned edges primitive.
///
/// Describes values associated with the edges of an [`Aabb`].
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AaEdges<T> {
    /// Value associated with the left edge.
    pub left: T,
    /// Value associated with the top edge.
    pub top: T,
    /// Value associated with the right edge.
    pub right: T,
    /// Value associated with the bottom edge.
    pub bottom: T,
}

/// Build an [`AaEdges`] primitive from a given set of values, in order.
#[must_use = "constructor"]
pub const fn aa_edges<T>(left: T, top: T, right: T, bottom: T) -> AaEdges<T> {
    AaEdges {
        left,
        top,
        right,
        bottom,
    }
}

impl<T: Clone> AaEdges<T> {
    /// Build an [`AaEdges`] primitive from a given length, where all edges have
    /// the same value.
    #[must_use = "constructor"]
    pub fn uniform(length: T) -> Self {
        aa_edges(length.clone(), length.clone(), length.clone(), length)
    }

    /// Build an [`AaEdges`] primitive from a given length, where both of the
    /// horizontal and vertical edges have the same value.
    #[must_use = "constructor"]
    pub fn cross_uniform(horizontal: T, vertical: T) -> Self {
        aa_edges(horizontal.clone(), vertical.clone(), horizontal, vertical)
    }
}

impl_primitive!([left, top, right, bottom] for AaEdges<T>);
impl_primitive!(@into_iter [left, top, right, bottom; 4] for AaEdges<T>);
impl_primitive!(@math [left, top, right, bottom] for AaEdges<T>);

/// This data structure represents a set of [`Aabb`]s, associated with
/// [`NodeId`]s.
///
/// Following the definition of `Aabb` and other geometric primitives defined in
/// [this module], we assume that the bounding boxes are laid out in a
/// [Cartesian coordinate system].
///
/// [this module]: self
/// [Cartesian coordinate system]: https://en.wikipedia.org/wiki/Cartesian_coordinate_system
///
/// The *process* of layout itself comprises all of the calculations required to
/// turn an abstract representation of [`Constraint`]s between nodes into one
/// representable by this type.
///
/// In the context of [elaboration](expie_elab), layout work is done through
/// *lowering* and *host finalization*.
///
/// [`Constraint`]: expie_solver::Constraint
#[derive(Default, Debug, Clone, derive_more::From, derive_more::Into)]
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
