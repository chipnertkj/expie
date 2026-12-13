//! Verify [`inset`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost, assert_matches_aabb,
    primitive::{IntoLength as _, aa_edges},
    term::{frame, inset, inset_uniform},
};

/// Test absolute-sized child pinned to a uniform inset give origin.
#[test]
fn inset_uniform_offsets_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (pad, pad_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, pad, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let pad = inset_uniform(10).mark(pad).child(child);
            let parent = frame(240, 120).mark(parent).child(pad);
            parent.lower(&mut cx);
            [parent_ref, pad_ref, child_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, pad, child] = [parent, pad, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 10., 40., 20.]);
    });
}

/// Test child sized to an asymmetric inset give-AABB.
#[test]
fn inset_asymmetric_edges() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (pad, pad_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let (parent, pad, child) = pass.cx(&mut effects, |mut cx| {
            let child = frame(1.gw(pad_ref), 1.gh(pad_ref)).mark(child);
            let pad = inset(aa_edges(10, 5, 20, 15)).mark(pad).child(child);
            let parent = frame(240, 120).mark(parent).child(pad);
            parent.lower(&mut cx);
            [parent_ref, pad_ref, child_ref]
                .map(|v| cx.marked_node(v).expect("node"))
                .into()
        });
        let layout = pass.finalize(effects).expect("layout");
        #[allow(clippy::tuple_array_conversions, reason = "wtf clippy")]
        let [parent, pad, child] = [parent, pad, child].map(|v| layout.get(&v));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 5., 210., 100.]);
    });
}
