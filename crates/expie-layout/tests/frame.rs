//! Verify [`frame`] lowering behavior.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost,
    primitive::{AaOffset, AaSize, Aabb, IntoLength as _},
    term::frame,
};

/// Assert that an [`Aabb`] matches the given values.
///
/// Coordinates are in the order of `[hpos, vpos, hsize, vsize]`.
macro_rules! assert_matches_aabb {
    ($left:expr => [$hpos:expr, $vpos:expr, $hsize:expr, $vsize:expr $(,)?]) => {
        assert_matches!(
            $left,
            Some(Aabb {
                origin: AaOffset {
                    horizontal: $hpos,
                    vertical: $vpos
                },
                size: AaSize {
                    horizontal: $hsize,
                    vertical: $vsize
                },
            })
        );
    };
}

#[test]
fn frame_absolute_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| frame(240, 120).lower(&mut cx));
        let layout = pass.finalize(effects).expect("layout");
        let mut layout_iter = layout.iter().map(|(_, aabb)| *aabb);
        // First frame node.
        assert_matches_aabb!(layout_iter.next() => [0., 0., 240., 120.]);
        // Only one frame node in test.
        assert_matches!(layout_iter.next(), None);
    });
}

#[test]
fn frame_relative_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (abs, abs_ref) = pass.marker(); // absolute size
        let (rel, rel_ref) = pass.marker(); // relative to abs
        let (abs, rel) = pass.cx(&mut effects, |mut cx| {
            let abs = frame(240, 120).mark(abs);
            let rel = frame(0.5.nw(abs_ref), 0.5.nh(abs_ref)).mark(rel);
            [abs, rel].lower(&mut cx);
            let abs = cx.marked_node(abs_ref).expect("abs");
            let rel = cx.marked_node(rel_ref).expect("rel");
            (abs, rel)
        });
        let layout = pass.finalize(effects).expect("layout");
        assert_matches_aabb!(layout.get(&abs) => [0., 0., 240., 120.]);
        assert_matches_aabb!(layout.get(&rel) => [0., 0., 120., 60.]);
    });
}
