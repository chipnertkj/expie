//! Verify [`array`] lowering and solve behavior.

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutHost, assert_matches_aabb, term_prelude::*};

/// Test horizontal packing, gap, and take-AABB size from the children.
#[test]
fn array_horizontal_packs_children_and_gap() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .gap(10)
                        .mark(row)
                        .child((frame(40, 20).mark(first), frame(40, 20).mark(second))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 90., 20.]);
        assert_matches_aabb!(first => [0., 0., 40., 20.]);
        assert_matches_aabb!(second => [50., 0., 40., 20.]);
    });
}

/// Test vertical packing, gap, and take-AABB size from the children.
#[test]
fn array_vertical_packs_children_and_gap() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            col => col_ref,
            first => first_ref,
            second => second_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 400)
                .mark(parent)
                .child(
                    Array::vertical()
                        .gap(5)
                        .mark(col)
                        .child((frame(60, 100).mark(first), frame(120, 200).mark(second))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, col_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, col, first, second] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 400.]);
        assert_matches_aabb!(col => [0., 0., 120., 305.]);
        assert_matches_aabb!(first => [0., 0., 60., 100.]);
        assert_matches_aabb!(second => [0., 105., 120., 200.]);
    });
}

/// Test backward travel places the last child at the start of the packing
/// axis.
#[test]
fn array_backward_reverses_travel_order() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .backward()
                        .gap(10)
                        .mark(row)
                        .child((frame(100, 40).mark(first), frame(50, 20).mark(second))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 160., 40.]);
        assert_matches_aabb!(second => [0., 0., 50., 20.]);
        assert_matches_aabb!(first => [60., 0., 100., 40.]);
    });
}

/// Test center cross-align places the shorter child in the array take-AABB
/// length on the packing cross-axis.
#[test]
fn array_center_cross_aligns_shorter_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .cross_align(CrossAlign::Center)
                        .mark(row)
                        .child((frame(30, 20).mark(first), frame(30, 40))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 60., 40.]);
        assert_matches_aabb!(first => [0., 10., 30., 20.]);
    });
}

/// Test stretch cross-align keeps children at the start when their cross
/// lengths already match the array take-AABB.
#[test]
fn array_stretch_matches_equal_child_cross_lengths() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .cross_align(CrossAlign::Stretch)
                        .mark(row)
                        .child((frame(30, 20).mark(first), frame(30, 20).mark(second))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 60., 20.]);
        assert_matches_aabb!(first => [0., 0., 30., 20.]);
        assert_matches_aabb!(second => [30., 0., 30., 20.]);
    });
}

/// Test stretch cross-align infers a child's unbound cross length from a
/// sibling with a definite cross length.
#[test]
fn array_stretch_infers_unbound_child_cross_length() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .cross_align(CrossAlign::Stretch)
                        .mark(row)
                        .child((frame(30, infer()).mark(first), frame(30, 40).mark(second))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 60., 40.]);
        assert_matches_aabb!(first => [0., 0., 30., 40.]);
        assert_matches_aabb!(second => [30., 0., 30., 40.]);
    });
}

/// Test an empty array solves to a zero take-AABB size.
#[test]
fn array_empty_solves_to_zero_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Array::horizontal().mark(row))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 0., 0.]);
    });
}

/// Test a single-child array matches the child take-AABB size when gap is set.
#[test]
fn array_single_child_ignores_gap() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Array::horizontal()
                        .gap(20)
                        .mark(row)
                        .child(frame(80, 60).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 80., 60.]);
        assert_matches_aabb!(child => [0., 0., 80., 60.]);
    });
}

/// Test backward travel packs three children from the last to the first.
#[test]
fn array_backward_packs_three_children() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            row => row_ref,
            first => first_ref,
            second => second_ref,
            third => third_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .child(Array::horizontal().backward().gap(10).mark(row).child((
                    frame(100, 40).mark(first),
                    frame(50, 20).mark(second),
                    frame(7, 20).mark(third),
                )))
                .lower(&mut cx);
        });
        let nodes =
            [row_ref, first_ref, second_ref, third_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [row, first, second, third] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(row => [0., 0., 177., 40.]);
        assert_matches_aabb!(third => [0., 0., 7., 20.]);
        assert_matches_aabb!(second => [17., 0., 50., 20.]);
        assert_matches_aabb!(first => [77., 0., 100., 40.]);
    });
}
