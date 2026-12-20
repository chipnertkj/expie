//! Verify [`flex`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutHost, assert_matches_aabb, term_prelude::*};

/// Test horizontal packing and take-AABB width of fit tracks.
#[test]
fn flex_fit_packs_frames_with_zero_gap() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(40, 20).mark(first);
            let second = frame(40, 20).mark(second);
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.fit(first).fit(second);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 40., 20.]);
        assert_matches_aabb!(second => [40., 0., 40., 20.]);
    });
}

/// Test vertical packing and take-AABB height of fit tracks.
#[test]
fn flex_vertical_fit_packs_frames() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            col => col_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(60, 40).mark(first);
            let second = frame(80, 20).mark(second);
            let col = Flex::vertical().mark(col).items(|cx| {
                cx.fit(first).fit(second);
            });
            let parent = frame(240, 120).mark(parent).child(col);
            parent.lower(&mut cx);
            [parent_ref, col_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, col, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(col => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 60., 40.]);
        assert_matches_aabb!(second => [0., 40., 80., 20.]);
    });
}

/// Test equal grow weights split the leftover main length equally.
///
/// Nested [`align`] children fill their tracks, so the solved child AABB is
/// the track AABB after the split and stretch.
#[test]
fn flex_equal_grow_splits_leftover_equally() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = align().mark(first);
            let second = align().mark(second);
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.grow(first).grow(second);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 120., 120.]);
        assert_matches_aabb!(second => [120., 0., 120., 120.]);
    });
}

/// Test grow weights split leftover in proportion to those weights.
#[test]
fn flex_grow_splits_leftover_by_weight() {
    for [first_weight, second_weight] in [[1., 2.], [1e-8, 2e-8], [f32::MAX / 2., f32::MAX]] {
        LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
            markers!(pass;
                parent => parent_ref,
                row => row_ref,
                first => first_ref,
                second => second_ref,
            );
            let nodes = pass.cx(&mut effects, |mut cx| {
                let first = align().mark(first);
                let second = align().mark(second);
                let row = Flex::horizontal().mark(row).items(|cx| {
                    cx.grow_by(first_weight, first)
                        .grow_by(second_weight, second);
                });
                let parent = frame(240, 120).mark(parent).child(row);
                parent.lower(&mut cx);
                [parent_ref, row_ref, first_ref, second_ref]
                    .map(|m| cx.marked_node(m).expect("node"))
            });
            let layout = pass.finalize(effects).expect("layout");
            let [parent, row, first, second] = nodes.map(|id| layout.get(id));
            assert_matches_aabb!(parent => [0., 0., 240., 120.]);
            assert_matches_aabb!(row => [0., 0., 240., 120.]);
            assert_matches_aabb!(first => [0., 0., 80., 120.]);
            assert_matches_aabb!(second => [80., 0., 160., 120.]);
        });
    }
}

/// Test that the largest child determines the length of a fit track.
#[test]
fn flex_fit_tracks_leave_leftover_for_grower() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(40, 20).mark(first);
            let second = align().mark(second);
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.fit((first, frame(60, 10)))
                    .fit(frame(20, 10))
                    .grow(second);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 40., 20.]);
        assert_matches_aabb!(second => [80., 0., 160., 120.]);
    });
}

/// Test that fit tracks can overflow while grow tracks take zero length.
#[test]
fn flex_fit_overflow_leaves_no_space_for_grow_tracks() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            fit => fit_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let row = Flex::horizontal().items(|cx| {
                cx.fit(frame(40, 20).mark(fit))
                    .grow(align().mark(first))
                    .grow_by(2., align().mark(second));
            });
            frame(30, 120).child(row).lower(&mut cx);
            [fit_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [fit, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(fit => [0., 0., 40., 20.]);
        assert_matches_aabb!(first => [40., 0., 0., 120.]);
        assert_matches_aabb!(second => [40., 0., 0., 120.]);
    });
}

/// Test that an absent item has no effect on the sizing of the remaining items.
#[test]
fn flex_absent_item_does_not_change_other_items_sizing() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = align().mark(first);
            let second = frame(40, 20).mark(second);
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.grow(None::<()>).grow(first).fit(second);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 200., 120.]);
        assert_matches_aabb!(second => [200., 0., 40., 20.]);
    });
}

/// Test a negative grow weight is treated as `0`.
#[test]
fn flex_negative_weight_is_zero() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(40, 20).mark(first);
            let second = align().mark(second);
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.grow_by(-1., first).grow(second);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(first => [0., 0., 40., 20.]);
        assert_matches_aabb!(second => [40., 0., 200., 120.]);
    });
}

/// Test backward travel places the last child at the start of the main axis.
#[test]
fn flex_backward_reverses_travel_order() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            first => first_ref,
            second => second_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let first = frame(100, 40).mark(first);
            let second = frame(50, 20).mark(second);
            let row = Flex::horizontal()
                .direction(LinearDirection::Backward)
                .mark(row)
                .items(|cx| {
                    cx.fit(first).fit(second);
                });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, first_ref, second_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, first, second] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(second => [0., 0., 50., 20.]);
        assert_matches_aabb!(first => [50., 0., 100., 40.]);
    });
}

/// Test that a nested flex fills its track on both axes.
#[test]
fn flex_stretch_fills_nested_flex_cross_length() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            row => row_ref,
            child => child_ref,
        );
        let nodes = pass.cx(&mut effects, |mut cx| {
            let child = align().mark(child);
            let column = Flex::vertical().items(|cx| {
                cx.grow(child);
            });
            let row = Flex::horizontal().mark(row).items(|cx| {
                cx.fit(frame(40, 20)).grow(column);
            });
            let parent = frame(240, 120).mark(parent).child(row);
            parent.lower(&mut cx);
            [parent_ref, row_ref, child_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [40., 0., 200., 120.]);
    });
}
