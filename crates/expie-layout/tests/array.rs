//! Verify [`array`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost, assert_matches_aabb,
    primitive::{CrossAlign, infer},
    term::{array_horizontal, array_vertical, frame},
};

/// Test horizontal packing, gap, and take-AABB size from the children.
#[test]
fn array_horizontal_packs_children_and_gap() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let (second, second_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(40, 20).mark(first);
            let second = frame(40, 20).mark(second);
            let row = array_horizontal().gap(10).mark(row).child((first, second));
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(&id));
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
        let (parent, parent_ref) = pass.marker();
        let (col, col_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let (second, second_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(60, 100).mark(first);
            let second = frame(120, 200).mark(second);
            let col = array_vertical().gap(5).mark(col).child((first, second));
            let parent = frame(240, 400).mark(parent).child(col);
            parent.lower(&mut cx);
            [parent_ref, col_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, col, first, second] = nodes.map(|id| layout.get(&id));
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
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let (second, second_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(100, 40).mark(first);
            let second = frame(50, 20).mark(second);
            let row = array_horizontal()
                .backward()
                .gap(10)
                .mark(row)
                .child((first, second));
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(&id));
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
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(30, 20).mark(first);
            let second = frame(30, 40);
            let row = array_horizontal()
                .cross_align(CrossAlign::Center)
                .mark(row)
                .child((first, second));
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first] = nodes.map(|id| layout.get(&id));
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
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let (second, second_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(30, 20).mark(first);
            let second = frame(30, 20).mark(second);
            let row = array_horizontal()
                .cross_align(CrossAlign::Stretch)
                .mark(row)
                .child((first, second));
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(&id));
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
        let (parent, parent_ref) = pass.marker();
        let (row, row_ref) = pass.marker();
        let (first, first_ref) = pass.marker();
        let (second, second_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(30, infer()).mark(first);
            let second = frame(30, 40).mark(second);
            let row = array_horizontal()
                .cross_align(CrossAlign::Stretch)
                .mark(row)
                .child((first, second));
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(&id));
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
        let nodes = pass.cx(&mut effects, |mut cx| {
            let row = array_horizontal().mark(row);
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row] = nodes.map(|id| layout.get(&id));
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
        let nodes = pass.cx(&mut effects, |mut cx| {
            let child = frame(80, 60).mark(child);
            let row = array_horizontal().gap(20).mark(row).child(child);
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, child_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, child] = nodes.map(|id| layout.get(&id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 80., 60.]);
        assert_matches_aabb!(child => [0., 0., 80., 60.]);
    });
}
