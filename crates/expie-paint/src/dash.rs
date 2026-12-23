//! Placement of dashes along paths.

use crate::kurbo::{BezPath, ParamCurveArclen as _, PathEl, RoundedRect, Shape};

/// Accuracy of curves, the same as in vello.
const PATH_ACCURACY: f64 = 0.01;

/// Accuracy of measured lengths.
const LENGTH_ACCURACY: f64 = 1e-6;

/// A path with a dash pattern in the form expected by [`Stroke::with_dashes`].
///
/// [`Stroke::with_dashes`]: crate::kurbo::Stroke::with_dashes
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DashPattern {
    /// The path to split into dashes.
    pub(crate) path: BezPath,
    /// Position in the pattern at which the path starts.
    pub(crate) offset: f64,
    /// Alternating lengths of dashes and gaps.
    pub(crate) lengths: Vec<f64>,
}

impl DashPattern {
    /// Place dashes of length `on`, separated by gaps of length `off`, along a
    /// path.
    ///
    /// Gaps of closed paths are resized to contain a whole number of dashes, so
    /// that the pattern continues where the ends of the path meet. Boxes also
    /// have a dash in the middle of every corner.
    ///
    /// Open paths, and those made of multiple parts, use the exact lengths.
    ///
    /// A `phase` of one moves every dash to the position of the next one.
    ///
    /// Returns [`None`] if there is no space for gaps.
    #[must_use = "constructor"]
    pub(crate) fn along(shape: &impl Shape, on: f64, off: f64, phase: f64) -> Option<Self> {
        // Moving by a whole number of dashes makes no difference.
        let phase = phase.rem_euclid(1.);
        let phase = if phase.is_finite() { phase } else { 0. };
        let mut path = shape.to_path(PATH_ACCURACY);
        if !close(&mut path) {
            return Some(Self {
                path,
                offset: -phase * (on + off),
                lengths: vec![on, off],
            });
        }
        let segments = path.segments();
        let length = segments
            .map(|segment| segment.arclen(LENGTH_ACCURACY))
            .sum();
        let rect = shape.as_rect().map(|rect| rect.to_rounded_rect(0.));
        let rect = rect.or_else(|| shape.as_rounded_rect());
        let (start, sections) = rect.map_or_else(
            || (0., vec![length]),
            |rect| {
                let (start, sides) = box_sides(rect, length);
                (start, sides.into())
            },
        );
        let gaps = find_gaps(&sections, on, off, phase);
        // The pattern begins with the dash before the first gap.
        let mut dash_start = gaps.last()?[1] - length;
        let offset = -(dash_start + start);
        let lengths = gaps.into_iter().flat_map(|[start, end]| {
            let dash = start - dash_start;
            dash_start = end;
            [dash, end - start]
        });
        Some(Self {
            path,
            offset,
            lengths: lengths.collect(),
        })
    }
}

/// Mark a path that ends where it starts as closed.
///
/// Returns `false` if the path is open, or made of multiple parts.
fn close(path: &mut BezPath) -> bool {
    /// Distance between both ends that is explained by rounding.
    const TOLERANCE: f64 = 1e-6;
    let elements = path.elements();
    let is_start = |element: &&PathEl| matches!(element, PathEl::MoveTo(_));
    if elements.iter().filter(is_start).count() != 1 {
        return false;
    }
    let [Some(PathEl::MoveTo(start)), Some(last)] = [elements.first(), elements.last()] else {
        return false;
    };
    // Some shapes, like ellipses, only return to the start.
    match last.end_point() {
        None => true,
        Some(end) if elements.len() > 2 && end.distance(*start) < TOLERANCE => {
            path.close_path();
            true
        }
        Some(_) => false,
    }
}

/// Place dashes along a closed path that is divided into sections of the given
/// lengths, and find the start and end of each gap between them.
///
/// Without any phase, every section begins in the middle of a dash.
fn find_gaps(sections: &[f64], on: f64, off: f64, phase: f64) -> Vec<[f64; 2]> {
    let mut total = 0.;
    let mut centers = Vec::new();
    for length in sections {
        let count = fit_count(*length, on, off);
        let period = length / f64::from(count);
        centers.extend((0..count).map(|i| (f64::from(i) + phase).mul_add(period, total)));
        total += length;
    }
    let next = centers.iter().skip(1).copied();
    let next = next.chain(centers.first().map(|first| first + total));
    // Dashes that are longer than a section may overlap, which leaves no gap.
    let gaps = centers.iter().zip(next).filter_map(|(&center, next)| {
        let [start, end] = [center + on / 2., next - on / 2.];
        (start < end).then_some([start, end])
    });
    gaps.collect()
}

/// Measure the sides of a box, between the middles of two corners.
///
/// Also returns the distance from the start of the path to the middle of the
/// first corner. `perimeter` is the length of the whole path.
fn box_sides(rect: RoundedRect, perimeter: f64) -> (f64, [f64; 4]) {
    let radii = rect.radii();
    // The path starts with the top left corner and continues clockwise.
    let radii = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ];
    let (width, height) = (rect.rect().width(), rect.rect().height());
    let total_radius: f64 = radii.iter().sum();
    // Length of half of a corner, relative to its radius. It differs slightly
    // from an exact circle, as the path is made of simpler curves.
    let half_corner = if total_radius > 0. {
        let straight = 2. * (width + height - total_radius);
        (perimeter - straight) / total_radius / 2.
    } else {
        0.
    };
    let lengths = [width, height, width, height];
    let sides = std::array::from_fn(|index| {
        let radii = radii[index] + radii[(index + 1) % 4];
        radii.mul_add(half_corner - 1., lengths[index])
    });
    (radii[0] * half_corner, sides)
}

/// Choose how many times to repeat a pattern along a section of a path.
fn fit_count(length: f64, on: f64, off: f64) -> u32 {
    let mut count = (length / (on + off)).round().max(1.);
    // Long dashes could take up most of the gap.
    if count > 1. && length / count - on < off / 2. {
        count -= 1.;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "at least one, and limited by the shortest pattern"
    )]
    let count = count as u32;
    count
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::DashPattern;
    use crate::kurbo::{self, BezPath, Circle, Ellipse, Line, PathEl, Rect, Shape};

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

    /// Split a path into its dashes, the same way as the renderer.
    fn dashes(pattern: &DashPattern) -> Vec<BezPath> {
        let elements = kurbo::dash(pattern.path.iter(), pattern.offset, &pattern.lengths);
        let mut dashes: Vec<BezPath> = Vec::new();
        for element in elements {
            if matches!(element, PathEl::MoveTo(_)) {
                dashes.push(BezPath::new());
            }
            dashes.last_mut().expect("dash").push(element);
        }
        dashes
    }

    #[test]
    fn corners_have_dashes() {
        let rect = Rect::new(0., 0., 103., 47.);
        for (on, off) in [(0.01, 12.), (12., 6.), (20., 1.)] {
            let pattern = DashPattern::along(&rect, on, off, 0.).expect("gaps");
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
        let pattern = DashPattern::along(&rect, 60., 5., 0.).expect("gaps");
        // Both dashes cover a short side and 30 pixels around it.
        assert_eq!(pattern.lengths, [107., 43., 107., 43.]);
        assert_eq!(pattern.offset, 77.);
        // Nothing is left of the gaps.
        assert_eq!(DashPattern::along(&rect, 110., 5., 0.), None);
    }

    #[test]
    fn rounded_corners_have_dashes() {
        let path = Rect::new(0., 0., 103., 47.).to_rounded_rect(10.);
        let pattern = DashPattern::along(&path, 5., 4., 0.).expect("gaps");
        let centers = dash_centers(&pattern);
        let arc = PI * 5.;
        // The path begins with the first corner.
        let [top, right] = [83. + arc, 27. + arc];
        let first = arc / 2.;
        for corner in [first, first + top, first + top + right] {
            assert!(
                (centers.iter()).any(|center| (center - corner).abs() < 0.01),
                "{centers:?}"
            );
        }
    }

    #[test]
    fn open_paths_keep_lengths() {
        let line = Line::new((0., 0.), (100., 0.));
        let pattern = DashPattern::along(&line, 12., 6., 0.5).expect("gaps");
        assert_eq!(pattern.lengths, [12., 6.]);
        // The first whole dash has moved forward by half of the pattern.
        assert!(has_center(&dash_centers(&pattern), 6. + 9.));
    }

    /// Assert that dashes keep their number and length while moving along a
    /// closed path, including across corners and the start of the path.
    #[track_caller]
    fn assert_consistent(path: &impl Shape) {
        for (on, off) in [(0.01, 12.), (4., 4.), (8., 6.)] {
            let at = |phase| DashPattern::along(path, on, off, phase).expect("gaps");
            let count = at(0.).lengths.len() / 2;
            for step in 0..200 {
                let phase = f64::from(step) / 200.;
                let dashes = dashes(&at(phase));
                // Rounding may leave a tiny piece where the ends meet.
                let lengths = dashes.iter().map(|dash| dash.perimeter(1e-6));
                let lengths: Vec<_> = lengths.filter(|&length| length > 1e-4).collect();
                assert_eq!(lengths.len(), count, "{on} {phase}");
                for length in lengths {
                    assert!((length - on).abs() < 1e-3, "{length} {on} {phase}");
                }
            }
        }
    }

    #[test]
    fn moving_dashes_are_consistent() {
        for (width, height) in [(236., 116.), (170., 80.), (60., 25.)] {
            let rect = Rect::new(0., 0., width, height);
            assert_consistent(&rect);
            assert_consistent(&rect.to_rounded_rect(12.));
            assert_consistent(&rect.to_rounded_rect((0., 4., 8., 12.)));
            assert_consistent(&Ellipse::from_rect(rect));
        }
        assert_consistent(&Circle::new((50., 50.), 40.));
        let triangle = "M10,10 L120,30 L40,90 Z";
        assert_consistent(&BezPath::from_svg(triangle).expect("path"));
    }

    /// The pattern looks the same after moving by a whole dash.
    #[test]
    fn phase_repeats() {
        let rect = Rect::new(0., 0., 103., 47.);
        let at = |phase| DashPattern::along(&rect, 8., 6., phase).expect("gaps");
        assert_eq!(at(0.), at(1.));
        assert_eq!(at(0.25), at(-2.75));
        assert_eq!(at(0.), at(f64::NAN));
        // Just before repeating, every dash is almost in the place of the next.
        let last = dash_centers(&at(1. - 1e-9));
        for center in &dash_centers(&at(0.))[1..] {
            assert!(last.iter().any(|last| (last - center).abs() < 1e-6));
        }
    }
}
