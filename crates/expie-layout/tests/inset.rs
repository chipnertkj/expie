//! Verify [`inset`] lowering and solve behavior.

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{LayoutHost, assert_matches_aabb, term_prelude::*};

/// Test absolute-sized child pinned to a uniform inset give origin.
#[test]
fn inset_uniform_offsets_child() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            pad => pad_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Inset::uniform(10)
                        .mark(pad)
                        .child(frame(40, 20).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, pad_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, pad, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 10., 40., 20.]);
    });
}

/// Test child sized to an asymmetric inset give-AABB.
#[test]
fn inset_asymmetric_edges() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            pad => pad_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(
                    Inset::edges(10, 5, 20, 15)
                        .mark(pad)
                        .child(frame(1.gw(pad_ref), 1.gh(pad_ref)).mark(child)),
                )
                .lower(&mut cx);
        });
        let nodes = [parent_ref, pad_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, pad, child] = nodes.map(|id| layout.aabb(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(pad => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [10., 5., 210., 100.]);
    });
}
