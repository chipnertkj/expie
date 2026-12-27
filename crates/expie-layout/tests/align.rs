//! Verify [`align`] lowering and solve behavior.

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutHost, assert_matches_aabb, term_prelude::*};

/// Test default centered align fills the parent and places the child in the
/// middle.
#[test]
fn align_default_centers_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            slot => slot_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(align().mark(slot).child(frame(40, 20).mark(child)))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, slot_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, slot, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(slot => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [100., 50., 40., 20.]);
    });
}

/// Test top-left origin and target plus an absolute offset.
#[test]
fn align_offset_shifts_top_left_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    align()
                        .origin(top_left())
                        .target(top_left())
                        .offset(aa_offset(10, 20))
                        .child(frame(40, 20).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 20., 40., 20.]);
    });
}

/// Test a parent origin that differs from the child target.
#[test]
fn align_origin_and_target_can_differ() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    align()
                        .origin(middle_center())
                        .target(top_left())
                        .child(frame(40, 20).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [120., 60., 40., 20.]);
    });
}

/// Test align fills an inset give-AABB.
#[test]
fn align_fills_inset_give() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            pad => pad_ref,
            slot => slot_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Inset::uniform(10)
                        .mark(pad)
                        .child(align().mark(slot).child(frame(40, 20))),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, pad_ref, slot_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, pad, slot] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(slot => [10., 10., 220., 100.]);
    });
}
