//! Verify [`margin`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost, assert_matches_aabb,
    primitive::aa_edges,
    term::{frame, margin},
};

/// Test absolute-sized child with asymmetric margin edges.
#[test]
fn margin_asymmetric_edges() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        let (parent, parent_ref) = pass.marker();
        let (wrap, wrap_ref) = pass.marker();
        let (child, child_ref) = pass.marker();
        let nodes = pass.cx(&mut effects, |mut cx| {
            let child = frame(40, 20).mark(child);
            let wrap = margin(aa_edges(10, 5, 20, 15)).mark(wrap).child(child);
            let parent = frame(240, 120).mark(parent).child(wrap);
            parent.lower(&mut cx);
            [parent_ref, wrap_ref, child_ref].map(|m| cx.marked_node(m).expect("node"))
        });
        let layout = pass.finalize(effects).expect("layout");
        let [parent, wrap, child] = nodes.map(|id| layout.get(&id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(wrap => [0., 0., 70., 40.]);
        assert_matches_aabb!(child => [10., 5., 40., 20.]);
    });
}
