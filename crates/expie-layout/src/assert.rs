//! Test assertion helpers.

/// Assert that an [`Aabb`] matches the given values.
///
/// Coordinates are in the order of `[hpos, vpos, hsize, vsize]`.
///
/// [`Aabb`]: crate::primitive::Aabb
#[macro_export]
macro_rules! assert_matches_aabb {
    ($left:expr => [$hpos:expr, $vpos:expr, $hsize:expr, $vsize:expr $(,)?]) => {
        assert_matches!(
            $left,
            Some($crate::primitive::Aabb {
                origin: $crate::primitive::AaOffset {
                    horizontal: $hpos,
                    vertical: $vpos
                },
                size: $crate::primitive::AaSize {
                    horizontal: $hsize,
                    vertical: $vsize
                },
            })
        );
    };
}
