//! Verify [`align`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost, assert_matches_aabb,
    primitive::{aa_offset, middle_center, top_left},
    term::{align, frame, inset_uniform},
};

/// Test default centered align fills the parent and places the child in the
/// middle.
#[test]
fn align_default_centers_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (slot, slot_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, slot, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let slot = align().mark(slot).child(child);
            let parent = frame(240, 120).mark(parent).child(slot);
            parent.lower(&mut cx);
            [parent_ref, slot_ref, child_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, slot, child] = [parent, slot, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(slot => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [100., 50., 40., 20.]);
    });
}

/// Test top-left origin and target plus an absolute offset.
#[test]
fn align_offset_shifts_top_left_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let slot = align()
                .origin(top_left())
                .target(top_left())
                .offset(aa_offset(10, 20))
                .child(child);
            let parent = frame(240, 120).mark(parent).child(slot);
            parent.lower(&mut cx);
            [parent_ref, child_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, child] = [parent, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 20., 40., 20.]);
    });
}

/// Test a parent origin that differs from the child target.
#[test]
fn align_origin_and_target_can_differ() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let slot = align()
                .origin(middle_center())
                .target(top_left())
                .child(child);
            let parent = frame(240, 120).mark(parent).child(slot);
            parent.lower(&mut cx);
            [parent_ref, child_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, child] = [parent, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [120., 60., 40., 20.]);
    });
}

/// Test align fills an inset give-AABB.
#[test]
fn align_fills_inset_give() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (pad, pad_ref) = pass.marker();
        let (slot, slot_ref) = pass.marker();
        let (parent, pad, slot) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20);
            let slot = align().mark(slot).child(child);
            let pad = inset_uniform(10).mark(pad).child(slot);
            let parent = frame(240, 120).mark(parent).child(pad);
            parent.lower(&mut cx);
            [parent_ref, pad_ref, slot_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, pad, slot] = [parent, pad, slot].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(slot => [10., 10., 220., 100.]);
    });
}
