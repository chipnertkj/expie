//! Built-in layout variable slot types.

use crate::primitive::{AaOffset, AaSize, Aabb};

/// A variable slot type for encoding the layout of primitive bounding box
/// geometry.

#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord, derive_more::Display)]
pub enum ProtocolSlot {
    /// An [`Aabb`] representing an area "taken" by a layout node.
    ///
    /// The `Take` AABB is a way for a layout node to declare to its parent how
    /// much space it actually "takes". It is also to be interpreted as a layout
    /// node's real size.
    #[display("take-{_0}")]
    Take(AabbSlot),
    /// An [`Aabb`] representing an area "given" by a layout node.
    ///
    /// The `Give` AABB is used to inform the layout children of the node, on
    /// where it expects the layout children to place themselves.
    #[display("give-{_0}")]
    Give(AabbSlot),
}

impl ProtocolSlot {
    /// Number of distinct protocol slots.
    pub(in crate::var) const COUNT: usize = AabbSlot::COUNT * 2; // includes take and give

    /// Position of this slot among all protocol slots.
    #[must_use = "getter"]
    pub(in crate::var) const fn index(self) -> usize {
        match self {
            Self::Take(slot) => slot.index(),
            Self::Give(slot) => slot.index() + AabbSlot::COUNT,
        }
    }

    /// Create an [`AaOffset`] of slots for [`Take`].
    ///
    /// [`Take`]: Self::Take
    #[must_use = "constructor"]
    pub fn position_take() -> AaOffset<Self> {
        AabbSlot::position().map(Self::Take)
    }

    /// Create an [`AaOffset`] of slots for [`Give`].
    ///
    /// [`Give`]: Self::Give
    #[must_use = "constructor"]
    pub fn position_give() -> AaOffset<Self> {
        AabbSlot::position().map(Self::Give)
    }

    /// Create an [`AaSize`] of slots for [`Take`].
    ///
    /// [`Take`]: Self::Take
    #[must_use = "constructor"]
    pub fn size_take() -> AaSize<Self> {
        AabbSlot::size().map(Self::Take)
    }

    /// Create an [`AaSize`] of slots for [`Give`].
    ///
    /// [`Give`]: Self::Give
    #[must_use = "constructor"]
    pub fn size_give() -> AaSize<Self> {
        AabbSlot::size().map(Self::Give)
    }

    /// Create an [`Aabb`] of slots for [`Take`].
    ///
    /// [`Take`]: Self::Take
    #[must_use = "constructor"]
    pub fn aabb_take() -> Aabb<Self> {
        AabbSlot::aabb().map(Self::Take)
    }

    /// Create an [`Aabb`] of slots for [`Give`].
    ///
    /// [`Give`]: Self::Give
    #[must_use = "constructor"]
    pub fn aabb_give() -> Aabb<Self> {
        AabbSlot::aabb().map(Self::Give)
    }
}

/// A layout variable slot corresponding to a coordinate of an [`Aabb`].
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord, derive_more::Display)]
pub enum AabbSlot {
    /// Horizontal position of an [`Aabb`].
    #[display("x")]
    X,
    /// Vertical position of an [`Aabb`].
    #[display("y")]
    Y,
    /// Horizontal size of an [`Aabb`].
    #[display("width")]
    Width,
    /// Vertical size of an [`Aabb`].
    #[display("height")]
    Height,
}

impl AabbSlot {
    /// Number of distinct AABB slots.
    const COUNT: usize = 4; // x, y, width, height

    /// Position of this slot among all AABB slots.
    #[must_use = "getter"]
    const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Width => 2,
            Self::Height => 3,
        }
    }

    /// Create an [`AaOffset`] containing corresponding [`AabbSlot`]
    /// coordinates.
    #[must_use = "constructor"]
    pub const fn position() -> AaOffset<Self> {
        AaOffset {
            x: Self::X,
            y: Self::Y,
        }
    }

    /// Create an [`AaSize`] containing corresponding [`AabbSlot`] coordinates.
    #[must_use = "constructor"]
    pub const fn size() -> AaSize<Self> {
        AaSize {
            width: Self::Width,
            height: Self::Height,
        }
    }

    /// Create an [`Aabb`] containing corresponding [`AabbSlot`] coordinates.
    #[must_use = "constructor"]
    pub const fn aabb() -> Aabb<Self> {
        let origin = Self::position();
        let size = Self::size();
        Aabb { origin, size }
    }

    /// Get a reference to the corresponding coordinate of an [`Aabb`].
    #[must_use = "getter"]
    pub const fn coord_ref<T>(self, of: &Aabb<T>) -> &T {
        match self {
            Self::X => &of.origin.x,
            Self::Y => &of.origin.y,
            Self::Width => &of.size.width,
            Self::Height => &of.size.height,
        }
    }

    /// Get a mutable reference to the corresponding coordinate of an [`Aabb`].
    #[must_use = "getter"]
    pub const fn coord_mut<T>(self, of: &mut Aabb<T>) -> &mut T {
        match self {
            Self::X => &mut of.origin.x,
            Self::Y => &mut of.origin.y,
            Self::Width => &mut of.size.width,
            Self::Height => &mut of.size.height,
        }
    }
}
