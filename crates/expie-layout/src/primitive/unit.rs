//! Conversion of units and scaleable coordinate spaces defined for the purposes
//! of [`Layout`].
//!
//! [`Layout`]: crate::primitive::Layout

use crate::primitive::{Float, Int, Value};

/// A length in units of [`Layout`] coordinate space.
/// Relative to `Layout`, it is the absolute coordinate unit for this crate.
///
/// [`Layout`]: crate::primitive::Layout
///
/// The layout unit is very similar and almost equivalent to a pixel on a
/// typical pixel-grid computer display. The only distinction is that, while
/// pixels are discrete, this type is represented by a floating-point number.
///
/// Values of this type can only be constructed through conversion from other
/// unit primitives.
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct LayoutLength(/** Actual value. */ Float);

impl LayoutLength {
    /// Convert self to a [`Float`].
    #[must_use = "result of a conversion"]
    pub const fn raw(self) -> Float {
        let Self(v) = self;
        v
    }
}

/// Pixels per inch.
///
/// A measure of how many [`LayoutLength`] units (or, discretely, [`Pixel`]s)
/// correspond to one inch of physical length when lowering [`Length`] variants
/// such as [`Inch`], [`Millimeter`], [`Centimeter`], and [`Point`].
///
/// [`LayoutLength`]: LayoutLength
/// [`Length`]: crate::primitive::Length
/// [`Inch`]: crate::primitive::Length::Inch
/// [`Millimeter`]: crate::primitive::Length::Millimeter
/// [`Centimeter`]: crate::primitive::Length::Centimeter
/// [`Point`]: crate::primitive::Length::Point
///
/// It is the factor used to convert between physical and layout coordinate
/// spaces.
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} ppi")]
pub struct Ppi(/** Actual value. */ pub Float);

/// Scale factor applied when converting [`SceneLength`] into [`LayoutLength`].
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("x{_0}")]
pub struct SceneScale(/** Actual value. */ pub Float);

/// Factors used to convert scene and physical coordinate space lengths into
/// [`LayoutLength`].
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct SceneMetrics {
    /// Scaling factor applied only to [`SceneLength`].
    pub scene_scale: SceneScale,
    /// Scaling factor applied only to physical lengths.
    /// Represents a ratio of [`Pixel`]s per physical inch.
    pub ppi: Ppi,
}

impl Default for SceneMetrics {
    fn default() -> Self {
        let scene_scale = SceneScale(1.);
        let ppi = Ppi(96.);
        Self { scene_scale, ppi }
    }
}

/// <https://en.wikipedia.org/wiki/Point_(typography)>
const PT_PER_IN: Float = 72.;
/// <https://en.wikipedia.org/wiki/Inch>
const MM_PER_IN: Float = 25.4;
/// <https://en.wikipedia.org/wiki/Centimeter>
const MM_PER_CM: Float = 10.;

/// Discrete version of [`LayoutLength`]: <https://en.wikipedia.org/wiki/Pixel>
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[display("{_0} px")]
pub struct Pixel(/** Actual value. */ pub Int);

impl Pixel {
    /// Convert a physical pixel length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self) -> LayoutLength {
        let Self(px) = self;
        let v = Value::Int(px);
        LayoutLength(v.to_float())
    }
}

/// A length in [`SceneUnit`]s.
///
/// [`SceneUnit`]: crate::primitive::Length::SceneUnit
///
/// Scene units are a logical unit of measurement, defined for the sake of
/// reasoning about layout in an abstract manner, irrelevant of the
/// properties of the display system used.
///
/// When using layout for displaying on a conventional pixel-grid screen, a
/// scene unit does not necessarily have to correspond to a pixel. Scene
/// units are additionally not discrete as they are represented using a
/// floating-point number.
///
/// Scene units are treated as having the same properties across the same
/// elaboration pass.
/// A scene length is convertible to [`LayoutLength`] by applying
/// [`SceneScale`].
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} su")]
pub struct SceneLength(/** Actual value. */ pub Float);

impl SceneLength {
    /// Convert a scene length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self, metrics: SceneMetrics) -> LayoutLength {
        let Self(su) = self;
        let SceneMetrics {
            scene_scale: SceneScale(scene_scale),
            ..
        } = metrics;
        LayoutLength(su * scene_scale)
    }
}

/// Physical unit: <https://en.wikipedia.org/wiki/Inch>
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} in")]
pub struct Inch(/** Actual value. */ pub Float);

impl Inch {
    /// Convert a physical inch length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self, metrics: SceneMetrics) -> LayoutLength {
        let Self(in_) = self;
        let SceneMetrics { ppi: Ppi(ppi), .. } = metrics;
        LayoutLength(in_ * ppi)
    }
}

/// Physical unit: <https://en.wikipedia.org/wiki/Millimeter>
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} mm")]
pub struct Millimeter(/** Actual value. */ pub Float);

impl Millimeter {
    /// Convert a physical millimeter length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self, metrics: SceneMetrics) -> LayoutLength {
        let Self(mm) = self;
        let SceneMetrics { ppi: Ppi(ppi), .. } = metrics;
        LayoutLength(mm * ppi / MM_PER_IN)
    }
}

/// Physical unit: <https://en.wikipedia.org/wiki/Centimeter>
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} cm")]
pub struct Centimeter(/** Actual value. */ pub Float);

impl Centimeter {
    /// Convert a physical centimeter length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self, metrics: SceneMetrics) -> LayoutLength {
        let Self(cm) = self;
        let SceneMetrics { ppi: Ppi(ppi), .. } = metrics;
        LayoutLength(cm * MM_PER_CM * ppi / MM_PER_IN)
    }
}

/// Physical unit: <https://en.wikipedia.org/wiki/Point_(typography)>
#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, PartialOrd)]
#[display("{_0} pt")]
pub struct Point(/** Actual value. */ pub Float);

impl Point {
    /// Convert a physical point length to [`LayoutLength`].
    #[must_use = "result of a conversion"]
    pub const fn to_layout(self, metrics: SceneMetrics) -> LayoutLength {
        let Self(pt) = self;
        let SceneMetrics { ppi: Ppi(ppi), .. } = metrics;
        LayoutLength(pt * ppi / PT_PER_IN)
    }
}

#[cfg(test)]
mod tests {
    use expie_solver::Tolerance;

    use super::*;
    use crate::primitive::IntoLength;

    const SCALE: Float = 2.;
    const PPI: Float = 96.;
    const METRICS: SceneMetrics = {
        let scene_scale = SceneScale(SCALE);
        let ppi = Ppi(PPI);
        SceneMetrics { scene_scale, ppi }
    };
    const TOLERANCE: Tolerance<Float> = Tolerance::<Float>::recommended();

    fn assert_layout(
        input: Float,
        expected: Float,
        metrics: SceneMetrics,
        convert: impl FnOnce(Float, SceneMetrics) -> Float,
    ) {
        let result = convert(input, metrics);
        assert!(
            TOLERANCE.eq_residual(expected, result),
            "expected: {expected}, result: {result}"
        );
    }

    #[test]
    fn pixel_to_layout() {
        assert_layout(3., 3., SceneMetrics::default(), |input, metrics| {
            input.px().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn pixel_ignores_scene_scale() {
        assert_layout(3., 3., METRICS, |input, metrics| {
            input.px().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn scene_uses_scene_scale() {
        assert_layout(3., 3. * SCALE, METRICS, |input, metrics| {
            input.su().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn scene_identity_at_default_scale() {
        assert_layout(3., 3., SceneMetrics::default(), |input, metrics| {
            input.su().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn inch_uses_ppi() {
        assert_layout(3., 3. * PPI, METRICS, |input, metrics| {
            input.in_().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn physical_ignores_scene_scale() {
        let same_ppi = SceneMetrics {
            scene_scale: SceneScale(1.),
            ppi: Ppi(PPI),
        };
        let scaled = METRICS;
        let length = 3.in_();
        let a = length.to_layout(same_ppi).expect("pure").raw();
        let b = length.to_layout(scaled).expect("pure").raw();
        assert!(
            TOLERANCE.eq_residual(a, b),
            "ppi-only conversion must match across scene_scale. unscaled={a}, scaled={b}"
        );
    }

    #[test]
    fn millimeter_to_layout() {
        assert_layout(3., 3. * PPI / MM_PER_IN, METRICS, |input, metrics| {
            input.mm().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn millimeter_inch_equivalence() {
        assert_layout(MM_PER_IN, PPI, METRICS, |input, metrics| {
            input.mm().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn centimeter_to_layout() {
        assert_layout(
            3.,
            3. * PPI * MM_PER_CM / MM_PER_IN,
            METRICS,
            |input, metrics| input.cm().to_layout(metrics).expect("pure").raw(),
        );
    }

    #[test]
    fn point_to_layout() {
        assert_layout(3., 3. * PPI / PT_PER_IN, METRICS, |input, metrics| {
            input.pt().to_layout(metrics).expect("pure").raw()
        });
    }

    #[test]
    fn point_inch_equivalence() {
        assert_layout(PT_PER_IN, PPI, METRICS, |input, metrics| {
            input.pt().to_layout(metrics).expect("pure").raw()
        });
    }
}
