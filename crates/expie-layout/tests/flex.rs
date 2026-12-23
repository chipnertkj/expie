//! Verify [`flex`] lowering and solve behavior.

use std::cell::RefCell;

use expie_elab::{
    EffectDialect, Host, NoEffects, PassCx, StableId, Term, markers, term_prelude::*,
    trait_prelude::*,
};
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.fit(frame(40, 20).mark(first));
                    cx.fit(frame(40, 20).mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::vertical().mark(col).items(|cx| {
                    cx.fit(frame(60, 40).mark(first));
                    cx.fit(frame(80, 20).mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, col_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.grow(align().mark(first));
                    cx.grow(align().mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
            pass.cx(&mut effects, |mut cx| {
                frame(240, 120)
                    .mark(parent)
                    .child(Flex::horizontal().mark(row).items(|cx| {
                        cx.grow_by(first_weight, align().mark(first));
                        cx.grow_by(second_weight, align().mark(second));
                    }))
                    .lower(&mut cx);
            });
            let nodes = [parent_ref, row_ref, first_ref, second_ref]
                .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.fit((frame(40, 20).mark(first), frame(60, 10)));
                    cx.fit(frame(20, 10));
                    cx.grow(align().mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(30, 120)
                .child(Flex::horizontal().items(|cx| {
                    cx.fit(frame(40, 20).mark(fit));
                    cx.grow(align().mark(first));
                    cx.grow_by(2., align().mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [fit_ref, first_ref, second_ref].map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.grow(None::<()>);
                    cx.grow(align().mark(first));
                    cx.fit(frame(40, 20).mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.grow_by(-1., frame(40, 20).mark(first));
                    cx.grow(align().mark(second));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Flex::horizontal()
                        .direction(LinearDirection::Backward)
                        .mark(row)
                        .items(|cx| {
                            cx.fit(frame(100, 40).mark(first));
                            cx.fit(frame(50, 20).mark(second));
                        }),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, first_ref, second_ref]
            .map(|m| pass.marked_node(m).expect("node"));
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
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(Flex::horizontal().mark(row).items(|cx| {
                    cx.fit(frame(40, 20));
                    cx.grow(Flex::vertical().items(|cx| cx.grow(align().mark(child))));
                }))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, row_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, row, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(row => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [40., 0., 200., 120.]);
    });
}

/// Term that records its identity.
struct Probe<'a>(&'a RefCell<Vec<StableId>>);

impl<'id, H: Host, D: EffectDialect, E> Term<'id, H, D, E> for Probe<'_> {
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>) {
        let Self(ids) = self;
        ids.borrow_mut().push(cx.stable_id());
    }
}

/// Test that tracks are identified by the code that adds them.
#[test]
fn flex_tracks_keep_identity_when_others_are_hidden() {
    let [shown, hidden] = [true, false].map(|shown| {
        let ids = RefCell::default();
        LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| {
                let row = Flex::horizontal().items(|items| {
                    if shown {
                        items.fit(Probe(&ids));
                    }
                    items.grow(Probe(&ids));
                    for _ in 0..3 {
                        items.fit((Probe(&ids), Probe(&ids)));
                    }
                });
                frame(240, 120).child(row).lower(&mut cx);
            });
            pass.finalize(effects).expect("layout");
        });
        ids.into_inner()
    });
    assert_eq!(shown.len(), 8);
    assert_eq!(shown[1..], hidden);
    assert!((1..shown.len()).all(|n| !shown[n..].contains(&shown[n - 1])));
}

/// Test that keyed tracks keep their identity when the loop order changes.
#[test]
fn flex_keyed_tracks_keep_identity_when_moved() {
    let [before, after] = [[1, 2, 3], [3, 1, 2]].map(|keys| {
        let ids = RefCell::default();
        LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| {
                let row = Flex::horizontal().items(|items| {
                    for key in keys {
                        items.fit(keyed(key, Probe(&ids)));
                    }
                    for key in keys {
                        items.grow(keyed(key, Probe(&ids)));
                    }
                });
                frame(240, 120).child(row).lower(&mut cx);
            });
            pass.finalize(effects).expect("layout");
        });
        ids.into_inner()
    });
    assert_eq!(after, [2, 0, 1, 5, 3, 4].map(|index: usize| before[index]));
    assert!((1..before.len()).all(|n| !before[n..].contains(&before[n - 1])));
}
