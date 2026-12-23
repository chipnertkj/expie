//! Geometric primitives for reasoning about the layout of terms on a 2D plane.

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
            pub fn merge<R, O, F: FnMut($gen_ty, R) -> O>(self, other: impl Into<$ty<R>>, mut f: F) -> $ty<O> {
                let other = other.into();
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

        impl<$gen_ty, OTHER: Into<Self>> std::ops::Add<OTHER> for $ty<$gen_ty>
        where
            $gen_ty: std::ops::Add<$gen_ty, Output = $gen_ty>,
        {
            type Output = Self;
            fn add(self, other: OTHER) -> Self {
                self.merge(other, |a, b| a + b)
            }
        }

        impl<$gen_ty, OTHER: Into<Self>> std::ops::Sub<OTHER> for $ty<$gen_ty>
        where
            $gen_ty: std::ops::Sub<$gen_ty, Output = $gen_ty>,
        {
            type Output = Self;
            fn sub(self, other: OTHER) -> Self {
                self.merge(other, |a, b| a - b)
            }
        }
    };
}

/// An extent of space on an axis spanning `length`, starting at `start`.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent<T> {
    /// The starting point of the extent.
    pub start: T,
    /// The length of the extent.
    pub length: T,
}

/// Build an [`Extent`] primitive from a given starting point and length.
#[must_use = "constructor"]
pub const fn extent<T>(start: T, length: T) -> Extent<T> {
    Extent { start, length }
}

/// Arbitrary value for each axis of the coordinate system.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Axes<T> {
    /// Value for the horizontal axis.
    pub horizontal: T,
    /// Value for the vertical axis.
    pub vertical: T,
}

/// Evaluate `$body` for each axis of the bound [`Axes`] values and build an
/// [`Axes`] from the two results.
///
/// Each `name = axes` binding must be an [`Axes`]. Inside `$body`, `name` is
/// let-bound as the value on the current axis (`$name.horizontal`, then
/// `$name.vertical`).
#[macro_export]
macro_rules! map_axes {
    ({$($name:ident = $axes:expr),+ $(,)?} => $body:block) => {{
        $(let $name: $crate::primitive::Axes<_> = $axes;)+
        $crate::primitive::axes(
            {
                $(let $name = $name.horizontal;)+
                $body
            },
            {
                $(let $name = $name.vertical;)+
                $body
            },
        )
    }};
}

/// Build an [`Axes`] primitive from a given value for each axis.
#[must_use = "constructor"]
pub const fn axes<T>(horizontal: T, vertical: T) -> Axes<T> {
    Axes {
        horizontal,
        vertical,
    }
}

impl<T: Clone> Axes<T> {
    /// Build an [`Axes`] primitive with uniform value for both axes.
    #[must_use = "constructor"]
    pub fn uniform(value: T) -> Self {
        axes(value.clone(), value)
    }
}

impl_primitive!([horizontal, vertical] for Axes<T>);
impl_primitive!(@into_iter [horizontal, vertical; 2] for Axes<T>);
impl_primitive!(@math [horizontal, vertical] for Axes<T>);

/// Axis-aligned offset primitive.
/// Represents a position relative to an arbitrary origin point.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AaOffset<T> {
    /// Coordinate offset from an origin point along the horizontal axis.
    pub x: T,
    /// Coordinate offset from an origin point along the vertical axis.
    pub y: T,
}

impl<T> From<Axes<T>> for AaOffset<T> {
    fn from(axes: Axes<T>) -> Self {
        aa_offset(axes.horizontal, axes.vertical)
    }
}

/// Build a [`AaOffset`].
#[must_use = "constructor"]
pub const fn aa_offset<T>(x: T, y: T) -> AaOffset<T> {
    AaOffset { x, y }
}

impl<T> AaOffset<T> {
    /// Convert an [`AaOffset`] into an arbitrary [`Axes`] primitive.
    #[must_use = "constructor"]
    pub fn into_axes(self) -> Axes<T> {
        axes(self.x, self.y)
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

impl_primitive!([x, y] for AaOffset<T>);
impl_primitive!(@into_iter [x, y; 2] for AaOffset<T>);
impl_primitive!(@math [x, y] for AaOffset<T>);

/// Axis-aligned size primitive.
/// Represents an area relative to an arbitrary origin point.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AaSize<T> {
    /// Length across the horizontal axis, measured from an origin point.
    pub width: T,
    /// Length across the vertical axis, measured from an origin point.
    pub height: T,
}

impl<T> AaSize<T> {
    /// Convert an [`AaSize`] into an arbitrary [`Axes`] primitive.
    #[must_use = "constructor"]
    pub fn into_axes(self) -> Axes<T> {
        axes(self.width, self.height)
    }
}

impl<T> From<Axes<T>> for AaSize<T> {
    fn from(axes: Axes<T>) -> Self {
        aa_size(axes.horizontal, axes.vertical)
    }
}

/// Build a [`AaSize`].
#[must_use = "constructor"]
pub const fn aa_size<T>(width: T, height: T) -> AaSize<T> {
    AaSize { width, height }
}

impl<T: Clone> AaSize<T> {
    /// Build a [`AaSize`] with uniform length for both horizontal and vertical
    /// axes.
    #[must_use = "constructor"]
    pub fn uniform(length: T) -> Self {
        aa_size(length.clone(), length)
    }
}

impl_primitive!([width, height] for AaSize<T>);
impl_primitive!(@into_iter [width, height; 2] for AaSize<T>);
impl_primitive!(@math [width, height] for AaSize<T>);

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

    /// Convert an [`Aabb`] into an [`Axes`] primitive of [`Extent`]s.
    #[must_use = "conversion"]
    pub fn extents(self) -> Axes<Extent<T>> {
        axes(
            extent(self.origin.x, self.size.width),
            extent(self.origin.y, self.size.height),
        )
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
    origin.x, origin.y,
    size.width, size.height;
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
#[derive(Debug, Clone)]
pub struct Layout<'id, T> {
    /// Each node in the layout, by node index.
    // PERF: Nodes are allocated consecutively, so they are indexed directly
    // instead of being hashed.
    nodes: Vec<Option<LayoutNode<'id, T>>>,
}

/// Solved geometry of a single node in a [`Layout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutNode<'id, T> {
    /// The node that the geometry belongs to.
    pub node: NodeId<'id>,
    /// Area taken by the node.
    pub take: Aabb<T>,
    /// Area given by the node to its children.
    ///
    /// This is [`None`] if the term that registered the node does not constrain
    /// its give-AABB.
    pub give: Option<Aabb<T>>,
}

impl<T> Default for Layout<'_, T> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<'id, T> Layout<'id, T> {
    /// Get the solved geometry of a node.
    fn node(&self, node_id: NodeId<'id>) -> Option<&LayoutNode<'id, T>> {
        self.nodes.get(node_id.erased().raw_value())?.as_ref()
    }

    /// Get the take-[`Aabb`] for a given [`NodeId`].
    ///
    /// This is the actual area of the node.
    #[must_use = "getter"]
    pub fn get(&self, node_id: NodeId<'id>) -> Option<&Aabb<T>> {
        self.node(node_id).map(|node| &node.take)
    }

    /// Get the give-[`Aabb`] for a given [`NodeId`].
    ///
    /// This is the area that the node provides to its children. It differs from
    /// the take-AABB for terms like [`inset`] and [`margin`].
    ///
    /// [`inset`]: crate::term::inset
    /// [`margin`]: crate::term::margin
    #[must_use = "getter"]
    pub fn give(&self, node_id: NodeId<'id>) -> Option<&Aabb<T>> {
        self.node(node_id)?.give.as_ref()
    }

    /// Iterate over the [`NodeId`]s and take-[`Aabb`]s present in the layout,
    /// in allocation order.
    #[must_use = "iterator"]
    pub fn iter(&self) -> impl Iterator<Item = (&NodeId<'id>, &Aabb<T>)> + '_ {
        let nodes = self.nodes.iter().flatten();
        nodes.map(|LayoutNode { node, take, .. }| (node, take))
    }
}

impl<'id, T> FromIterator<LayoutNode<'id, T>> for Layout<'id, T> {
    fn from_iter<I: IntoIterator<Item = LayoutNode<'id, T>>>(iter: I) -> Self {
        let mut nodes = Vec::new();
        for node in iter {
            let index = node.node.erased().raw_value();
            if index >= nodes.len() {
                nodes.resize_with(index + 1, || None);
            }
            nodes[index] = Some(node);
        }
        Self { nodes }
    }
}
