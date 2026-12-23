//! Verify [`margin`] lowering and solve behavior.

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutHost, assert_matches_aabb, term_prelude::*};

/// Test absolute-sized child with asymmetric margin edges.
#[test]
fn margin_asymmetric_edges() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            wrap => wrap_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Margin::edges(10, 5, 20, 15)
                        .mark(wrap)
                        .child(frame(40, 20).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, wrap_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, wrap, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(wrap => [0., 0., 70., 40.]);
        assert_matches_aabb!(child => [10., 5., 40., 20.]);
        // The area given to children excludes the margin.
        assert_matches_aabb!(layout.give(nodes[1]) => [10., 5., 40., 20.]);
    });
}
