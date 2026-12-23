//! Placement of dashes along boxes.

use std::f64::consts::FRAC_PI_2;

use crate::kurbo::{RoundedRect, Shape};

/// A dash pattern in the form expected by [`Stroke::with_dashes`].
///
/// [`Stroke::with_dashes`]: crate::kurbo::Stroke::with_dashes
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DashPattern {
    /// Distance between the start of the pattern and the start of the path.
    pub(crate) offset: f64,
    /// Alternating lengths of dashes and gaps.
    pub(crate) lengths: Vec<f64>,
}

impl DashPattern {
    /// Place dashes of length `on`, separated by gaps of length `off`, along a
    /// path.
    ///
    /// Boxes have a dash in the middle of every corner. Their gaps are resized
    /// for each side to contain a whole number of dashes.
    #[must_use = "constructor"]
    pub(crate) fn along(path: &impl Shape, on: f64, off: f64) -> Self {
        let rect = path.as_rect().map(|rect| rect.to_rounded_rect(0.));
        let rect = rect.or_else(|| path.as_rounded_rect());
        let unfitted = || Self {
            offset: 0.,
            lengths: vec![on, off],
        };
        rect.map_or_else(unfitted, |rect| Self::around(rect, on, off))
    }

    /// Place dashes around a box.
    fn around(rect: RoundedRect, on: f64, off: f64) -> Self {
        let radii = rect.radii();
        let (width, height) = (rect.rect().width(), rect.rect().height());
        // The path starts with the top left corner and continues clockwise.
        let radii = [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ];
        let sides = [width, height, width, height];
        let sides = std::array::from_fn::<_, 4, _>(|index| {
            // Sides are measured between the middles of two corners.
            let radii = radii[index] + radii[(index + 1) % 4];
            FitSide::new(radii.mul_add(FRAC_PI_2 / 2. - 1., sides[index]), on, off)
        });
        // Dashes in the corners are shared by two sides. The halves differ if
        // one of the sides is too short for a whole dash.
        let corner = |index: usize| f64::midpoint(sides[(index + 3) % 4].on, sides[index].on);
        let lengths = sides.iter().enumerate().flat_map(|(index, side)| {
            let inner = std::iter::repeat_n([side.on, side.off], side.count - 1);
            std::iter::once([corner(index), side.off]).chain(inner)
        });
        Self {
            offset: sides[3].on.mul_add(0.5, -radii[0] * FRAC_PI_2 / 2.),
            lengths: lengths.flatten().collect(),
        }
    }
}

/// A dash pattern that fits one side of a box.
///
/// Starts and ends in the middle of a dash.
#[derive(Debug, Clone, Copy)]
struct FitSide {
    /// Number of times that the pattern repeats.
    count: usize,
    /// Length of each dash.
    on: f64,
    /// Length of each gap.
    off: f64,
}

impl FitSide {
    /// Fit a pattern to the length of a side.
    #[must_use = "constructor"]
    fn new(length: f64, on: f64, off: f64) -> Self {
        let mut count = (length / (on + off)).round().max(1.);
        // Long dashes could take up most of the gap.
        if count > 1. && length / count - on < off / 2. {
            count -= 1.;
        }
        let period = length / count;
        let on = on.min(period);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at least one"
        )]
        let count = count as usize;
        Self {
            count,
            on,
            off: period - on,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::DashPattern;
    use crate::kurbo::{Line, Rect, Shape};

    /// Find the middle of each dash, as a distance from the start of the path.
    fn dash_centers(pattern: &DashPattern) -> Vec<f64> {
        let mut start = -pattern.offset;
        let mut centers = Vec::new();
        for pair in pattern.lengths.chunks(2) {
            centers.push(start + pair[0] / 2.);
            start += pair[0] + pair[1];
        }
        centers
    }

    /// Whether any of `centers` is at `distance`.
    fn has_center(centers: &[f64], distance: f64) -> bool {
        centers
            .iter()
            .any(|center| (center - distance).abs() < 1e-9)
    }

    #[test]
    fn corners_have_dashes() {
        let rect = Rect::new(0., 0., 103., 47.);
        for (on, off) in [(0.01, 12.), (12., 6.), (20., 1.)] {
            let pattern = DashPattern::along(&rect, on, off);
            let total: f64 = pattern.lengths.iter().sum();
            assert!((total - rect.perimeter(0.)).abs() < 1e-9);
            let centers = dash_centers(&pattern);
            for corner in [0., 103., 150., 253.] {
                assert!(has_center(&centers, corner), "{on} {off}: {centers:?}");
            }
        }
    }

    /// Short sides are covered entirely, and long ones stay symmetrical.
    #[test]
    fn dashes_longer_than_side() {
        let rect = Rect::new(0., 0., 103., 47.);
        let DashPattern { offset, lengths } = DashPattern::along(&rect, 60., 5.);
        // The left side is covered by the end of the pattern.
        assert_eq!(offset, 23.5);
        // Half of a dash on both ends of the top side, then all of the right.
        assert_eq!(lengths, [53.5, 43., 53.5, 0., 53.5, 43., 53.5, 0.]);
    }

    #[test]
    fn rounded_corners_have_dashes() {
        let path = Rect::new(0., 0., 103., 47.).to_rounded_rect(10.);
        let centers = dash_centers(&DashPattern::along(&path, 5., 4.));
        let arc = PI * 5.;
        // The path begins with the first corner.
        let [top, right] = [83. + arc, 27. + arc];
        let first = arc / 2.;
        for corner in [first, first + top, first + top + right] {
            assert!(has_center(&centers, corner), "{centers:?}");
        }
    }

    #[test]
    fn other_paths_keep_lengths() {
        let line = Line::new((0., 0.), (100., 0.));
        let pattern = DashPattern::along(&line, 12., 6.);
        assert_eq!(pattern.lengths, [12., 6.]);
    }
}
