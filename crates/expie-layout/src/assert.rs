//! Test assertion helpers.

/// Assert that an [`Aabb`] matches the given values.
///
/// Coordinates are in the order of `[x, y, width, height]`.
///
/// [`Aabb`]: crate::primitive::Aabb
#[macro_export]
macro_rules! assert_matches_aabb {
    ($left:expr => [$x:expr, $y:expr, $width:expr, $height:expr $(,)?]) => {
        ::std::assert_matches!(
            $left,
            Some($crate::primitive::Aabb {
                origin: $crate::primitive::AaOffset { x: $x, y: $y },
                size: $crate::primitive::AaSize {
                    width: $width,
                    height: $height
                },
            })
        );
    };
}
