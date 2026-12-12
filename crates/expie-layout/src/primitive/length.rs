//! Constraint-friendly [`Length`] type.

use delegate_match::delegate_match;
use expie_elab::MarkerRef;

use crate::{
    AabbSlot, ProtocolSlot,
    primitive::{
        Centimeter, Float, Inch, Int, LayoutLength, Millimeter, Pixel, Point, SceneMetrics,
        SceneUnit,
    },
};

/// A dynamically typed raw value for layout calculations.
///
/// This type implements lossy conversions between [`Float`] and [`Int`].
#[derive(
    derive_more::Display,
    derive_more::Unwrap,
    derive_more::TryUnwrap,
    derive_more::IsVariant,
    derive_more::From,
    Clone,
    Copy,
    Debug,
    PartialEq,
    PartialOrd,
)]
pub enum Value {
    /// A floating point value.
    Float(Float),
    /// An integer value.
    Int(Int),
}

impl Value {
    /// Convert this [`Value`] to a [`Float`].
    ///
    /// This is either a lossless type unwrap or a lossy conversion.
    #[must_use = "result of a conversion"]
    pub const fn to_float(self) -> Float {
        match self {
            Self::Float(v) => v,
            Self::Int(v) => Self::int_to_float(v),
        }
    }

    /// Convert this [`Value`] to an [`Int`].
    ///
    /// This is either a lossless type unwrap or a lossy conversion.
    #[must_use = "result of a conversion"]
    pub const fn to_int(self) -> Int {
        match self {
            Self::Float(v) => Self::float_to_int(v),
            Self::Int(v) => v,
        }
    }

    /// Convert a [`Float`] to an [`Int`] by rounding via
    /// [`Float::round_ties_even`] and casting.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "this explicit lossy conversion rounds first"
    )]
    #[must_use = "result of a conversion"]
    const fn float_to_int(v: Float) -> Int {
        v.round_ties_even() as Int
    }

    /// Convert an [`Int`] to a [`Float`] by casting.
    #[allow(
        clippy::cast_precision_loss,
        reason = "explicitly permits conversion from the integer domain into floating point coordinates"
    )]
    #[must_use = "result of a conversion"]
    const fn int_to_float(v: Int) -> Float {
        v as Float
    }
}

/// A length that is dependent on a layout node's protocol defined AABB-slot.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, derive_more::Display)]
#[display("{slot} x{coeff:.2}")]
pub struct ProtocolLength<'id> {
    /// The target node.
    pub target: MarkerRef<'id>,
    /// The protocol slot to reference.
    pub slot: ProtocolSlot,
    /// The coefficient of the length taken from the node.
    pub coeff: Float,
}

impl<'id> ProtocolLength<'id> {
    /// Convenience constructor for creating a [`ProtocolLength`] from any value
    /// coercible to [`Value`].
    pub fn new(coeff: impl Into<Value>, target: MarkerRef<'id>, slot: ProtocolSlot) -> Self {
        ProtocolLength {
            target,
            slot,
            coeff: coeff.into().to_float(),
        }
    }
}

/// A parameter quantifying the distance between origin and target points in
/// coordinate space.
///
/// May be represented directly through various units, or indirectly, by
/// referencing a layout node and its calculated properties.
#[derive(
    derive_more::From,
    derive_more::Display,
    derive_more::Unwrap,
    derive_more::TryUnwrap,
    derive_more::IsVariant,
    Clone,
    Copy,
    Debug,
    PartialEq,
    PartialOrd,
)]
pub enum Length<'id> {
    /// Logical, scaled unit of measurement.
    SceneUnit(SceneUnit),
    /// Discrete unit of measurement that is never scaled.
    Pixel(Pixel),
    /// Protocol length.
    Protocol(ProtocolLength<'id>),
    /// Physical unit.
    Millimeter(Millimeter),
    /// Physical unit.
    Centimeter(Centimeter),
    /// Physical unit.
    Inch(Inch),
    /// Physical unit.
    Point(Point),
}

/// Treat any value coercible to [`Value`] as a [`SceneUnit`] when
/// converting to [`Length`].
///
/// This makes it so that functions which accept `impl Into<Length>` treat such
/// values as [`SceneUnit`]s.
impl<V: Into<Value>> From<V> for Length<'_> {
    fn from(value: V) -> Self {
        value.into().su().into()
    }
}

/// Error holding information about the dependency that must be resolved before
/// this length can be computed.
// TODO: this could be private with more encapsulated api
#[derive(Debug, thiserror::Error)]
#[error("length dependent on node")]
pub struct LengthPending<'id>(pub ProtocolLength<'id>);

impl<'id> Length<'id> {
    /// Convert this [`Length`] to a [`LayoutLength`].
    ///
    /// # Errors
    /// - [`LengthPending`] if the length is dependent on a node and cannot be
    ///   resolved just through scene metrics.
    // TODO: this could be private with more encapsulated api
    #[must_use = "result of a conversion"]
    pub const fn to_layout(
        self,
        metrics: SceneMetrics,
    ) -> Result<LayoutLength, LengthPending<'id>> {
        delegate_match!(match self {
            Self::Pixel(v) => Ok(v.to_layout()),
            Self::{ SceneUnit, Millimeter, Centimeter, Inch, Point }(v) => Ok(v.to_layout(metrics)),
            Self::Protocol(v) => Err(LengthPending(v)),
        })
    }
}

/// An extension trait for converting from primitive types to [`Length`].
pub trait IntoLength<'id>: Sized {
    /// Convert to [`SceneUnit`].
    fn su(self) -> SceneUnit;
    /// Convert to [`Pixel`].
    fn px(self) -> Pixel;
    /// Convert to a [`ProtocolLength`] for take-AABB horizontal position
    /// slot.
    fn tx(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for take-AABB vertical position slot.
    fn ty(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for take-AABB horizontal size slot.
    fn tw(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for take-AABB vertical size slot.
    fn th(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for give-AABB horizontal position
    /// slot.
    fn gx(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for give-AABB vertical position slot.
    fn gy(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for give-AABB horizontal size slot.
    fn gw(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to a [`ProtocolLength`] for give-AABB vertical size slot.
    fn gh(self, target: MarkerRef<'id>) -> ProtocolLength<'id>;
    /// Convert to [`Millimeter`].
    fn mm(self) -> Millimeter;
    /// Convert to [`Centimeter`].
    fn cm(self) -> Centimeter;
    /// Convert to [`Inch`].
    fn in_(self) -> Inch;
    /// Convert to [`Point`].
    fn pt(self) -> Point;
}

impl<'id, T: Into<Value>> IntoLength<'id> for T {
    fn su(self) -> SceneUnit {
        SceneUnit(self.into().to_float())
    }
    fn px(self) -> Pixel {
        Pixel(self.into().to_int())
    }
    fn tx(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Take(AabbSlot::Hpos))
    }
    fn ty(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Take(AabbSlot::Vpos))
    }
    fn tw(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Take(AabbSlot::Hsize))
    }
    fn th(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Take(AabbSlot::Vsize))
    }
    fn gx(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Give(AabbSlot::Hpos))
    }
    fn gy(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Give(AabbSlot::Vpos))
    }
    fn gw(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Give(AabbSlot::Hsize))
    }
    fn gh(self, target: MarkerRef<'id>) -> ProtocolLength<'id> {
        ProtocolLength::new(self, target, ProtocolSlot::Give(AabbSlot::Vsize))
    }
    fn mm(self) -> Millimeter {
        Millimeter(self.into().to_float())
    }
    fn cm(self) -> Centimeter {
        Centimeter(self.into().to_float())
    }
    fn in_(self) -> Inch {
        Inch(self.into().to_float())
    }
    fn pt(self) -> Point {
        Point(self.into().to_float())
    }
}
