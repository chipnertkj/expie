//! Constraint-friendly [`Length`] type.

use expie_elab::MarkerRef;

use crate::{
    AabbSlot, LayoutSlot, ProtocolSlot,
    primitive::{
        Centimeter, Float, Inch, Int, LayoutLength, Millimeter, Pixel, Point, SceneLength,
        SceneMetrics,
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

/// A length that is dependent on a layout node.
///
/// The actual length source is not specified here.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, derive_more::Display)]
#[display("{target}x{coeff:.2}")]
pub struct NodeLength<'a> {
    /// The coefficient of the length taken from the node.
    pub coeff: Float,
    /// The target node.
    pub target: MarkerRef<'a>,
}

impl<'id> NodeLength<'id> {
    /// Create a new [`NodeLength`] with the given coefficient and target node.
    #[must_use = "constructor"]
    pub fn new(coeff: impl Into<Value>, target: impl Into<MarkerRef<'id>>) -> Self {
        let coeff = coeff.into().to_float();
        let target = target.into();
        Self { coeff, target }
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
    /// Logical, scaled unit of measurement. See [`SceneLength`].
    SceneUnit(SceneLength),
    /// Discrete unit of measurement that is never scaled. See [`Pixel`].
    Pixel(Pixel),
    /// References the node's take horizontal position via [`NodeLength`].
    #[display("{_0} tx")]
    #[from(skip)]
    TakeHpos(NodeLength<'id>),
    /// References the node's take vertical position via [`NodeLength`].
    #[display("{_0} ty")]
    #[from(skip)]
    TakeVpos(NodeLength<'id>),
    /// References the node's take horizontal size via [`NodeLength`].
    #[display("{_0} tw")]
    #[from(skip)]
    TakeHsize(NodeLength<'id>),
    /// References the node's take vertical size via [`NodeLength`].
    #[display("{_0} th")]
    #[from(skip)]
    TakeVsize(NodeLength<'id>),
    /// References the node's give horizontal position via [`NodeLength`].
    #[display("{_0} gx")]
    #[from(skip)]
    GiveHpos(NodeLength<'id>),
    /// References the node's give vertical position via [`NodeLength`].
    #[display("{_0} gy")]
    #[from(skip)]
    GiveVpos(NodeLength<'id>),
    /// References the node's give horizontal size via [`NodeLength`].
    #[display("{_0} gw")]
    #[from(skip)]
    GiveHsize(NodeLength<'id>),
    /// References the node's give vertical size via [`NodeLength`].
    #[display("{_0} gh")]
    #[from(skip)]
    GiveVsize(NodeLength<'id>),
    /// Physical unit. See [`Millimeter`].
    Millimeter(Millimeter),
    /// Physical unit. See [`Centimeter`].
    Centimeter(Centimeter),
    /// Physical unit. See [`Inch`].
    Inch(Inch),
    /// Physical unit. See [`Point`].
    Point(Point),
}

impl<V: Into<Value>> From<V> for Length<'_> {
    fn from(value: V) -> Self {
        value.into().su()
    }
}

/// Error holding information about the dependency that must be resolved before
/// this length can be computed.
// TODO: this could be private with more encapsulated api
#[derive(Debug, thiserror::Error)]
#[error("length dependent on node {target}: {slot} x {coeff:.2}")]
pub struct LengthPending<'id> {
    /// The node that this length is dependent on.
    pub target: MarkerRef<'id>,
    /// The layout slot that this length constraint refers to.
    pub slot: LayoutSlot,
    /// The coefficient of the length taken from the node.
    pub coeff: Float,
}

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
        delegate_match::delegate_match!(match self {
            Self::Pixel(v) => Ok(v.to_layout()),
            Self::{
                SceneUnit, Millimeter, Centimeter, Inch, Point
            }(v) => Ok(v.to_layout(metrics)),
            Self::{
                TakeHpos: Hpos, TakeVpos: Vpos, TakeHsize: Hsize, TakeVsize: Vsize
            }(NodeLength { coeff, target }) => {
                let slot = LayoutSlot::Protocol(ProtocolSlot::Take(AabbSlot::$assoc_ts));
                Err(LengthPending { target, slot, coeff })
            }
            Self::{
                GiveHpos: Hpos, GiveVpos: Vpos, GiveHsize: Hsize, GiveVsize: Vsize
            }(NodeLength { coeff, target }) => {
                let slot = LayoutSlot::Protocol(ProtocolSlot::Give(AabbSlot::$assoc_ts));
                Err(LengthPending { target, slot, coeff })
            },
        })
    }
}

/// An extension trait for converting from primitive types to [`Length`].
pub trait IntoLength<'id>: Sized {
    /// Convert to [`Length::SceneUnit`].
    fn su(self) -> Length<'id>;
    /// Convert to [`Length::Pixel`].
    fn px(self) -> Length<'id>;
    /// Convert to [`Length::TakeHpos`].
    fn tx(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::TakeVpos`].
    fn ty(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::TakeHsize`].
    fn tw(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::TakeVsize`].
    fn th(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::GiveHpos`].
    fn gx(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::GiveVpos`].
    fn gy(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::GiveHsize`].
    fn gw(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::GiveVsize`].
    fn gh(self, target: impl Into<MarkerRef<'id>>) -> Length<'id>;
    /// Convert to [`Length::Millimeter`].
    fn mm(self) -> Length<'id>;
    /// Convert to [`Length::Centimeter`].
    fn cm(self) -> Length<'id>;
    /// Convert to [`Length::Inch`].
    fn in_(self) -> Length<'id>;
    /// Convert to [`Length::Point`].
    fn pt(self) -> Length<'id>;
}

impl<'id, T: Into<Value>> IntoLength<'id> for T {
    fn su(self) -> Length<'id> {
        Length::SceneUnit(SceneLength(self.into().to_float()))
    }

    fn px(self) -> Length<'id> {
        Length::Pixel(Pixel(self.into().to_int()))
    }

    fn tx(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::TakeHpos(NodeLength::new(self, target))
    }

    fn ty(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::TakeVpos(NodeLength::new(self, target))
    }

    fn tw(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::TakeHsize(NodeLength::new(self, target))
    }

    fn th(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::TakeVsize(NodeLength::new(self, target))
    }

    fn gx(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::GiveHpos(NodeLength::new(self, target))
    }

    fn gy(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::GiveVpos(NodeLength::new(self, target))
    }

    fn gw(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::GiveHsize(NodeLength::new(self, target))
    }

    fn gh(self, target: impl Into<MarkerRef<'id>>) -> Length<'id> {
        Length::GiveVsize(NodeLength::new(self, target))
    }

    fn mm(self) -> Length<'id> {
        Length::Millimeter(Millimeter(self.into().to_float()))
    }

    fn cm(self) -> Length<'id> {
        Length::Centimeter(Centimeter(self.into().to_float()))
    }

    fn in_(self) -> Length<'id> {
        Length::Inch(Inch(self.into().to_float()))
    }

    fn pt(self) -> Length<'id> {
        Length::Point(Point(self.into().to_float()))
    }
}
