//! Verify [`frame`] lowering and solve behavior.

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

/// Test absolute-sized frame.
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

/// Test frame relative-sized to other frame.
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
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [abs, rel] = [abs, rel].map(|v| layout.get(&v));
        assert_matches_aabb!(abs => [0., 0., 240., 120.]);
        assert_matches_aabb!(rel => [0., 0., 120., 60.]);
    });
}

/// Test child frame under another frame.
///
/// This also requires parent to pin children to its origin.
#[test]
fn frame_child_pinned_to_parent_origin() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let parent = frame(240, 120).mark(parent).child(child);
            parent.lower(&mut cx);
            let parent = cx.marked_node(parent_ref).expect("parent");
            let child = cx.marked_node(child_ref).expect("child");
            (parent, child)
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, child] = [parent, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [0., 0., 40., 20.]);
    });
}

/// Test child frame relative-sized to parent frame.
///
/// This also requires parent to pin children to its origin.
#[test]
fn frame_child_relative_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(0.5.nw(parent_ref), 0.5.nh(parent_ref)).mark(child);
            let parent = frame(240, 120).mark(parent).child(child);
            parent.lower(&mut cx);
            let parent = cx.marked_node(parent_ref).expect("parent");
            let child = cx.marked_node(child_ref).expect("child");
            (parent, child)
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, child] = [parent, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [0., 0., 120., 60.]);
    });
}
