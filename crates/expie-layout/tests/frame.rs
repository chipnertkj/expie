//! Verify [`frame`] lowering and solve behavior.

use std::assert_matches;

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{
    LayoutHost, assert_matches_aabb,
    primitive::unit::{Ppi, SceneMetrics, SceneScale},
    term_prelude::*,
};

/// Test absolute-sized frame.
#[test]
fn frame_absolute_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| frame(240, 120).lower(&mut cx));
        let layout = pass.finalize(effects).expect("layout");
        let mut layout_iter = layout.iter().map(|(_, aabb)| *aabb);
        // First frame node.
        assert_matches_aabb!(layout_iter.next() => [0., 0., 240., 120.]);
        // Only one frame node in test.
        assert_matches!(layout_iter.next(), None);
    });
}

/// Test frame relative-sized to other frame.
#[test]
fn frame_relative_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            abs => abs_ref,
            rel => rel_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            let abs = frame(240, 120).mark(abs);
            let rel = frame(0.5.tw(abs_ref), 0.5.th(abs_ref)).mark(rel);
            (abs, rel).lower(&mut cx);
        });
        let nodes = [abs_ref, rel_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [abs, rel] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(abs => [0., 0., 240., 120.]);
        assert_matches_aabb!(rel => [0., 0., 120., 60.]);
    });
}

/// Test child frame under another frame.
///
/// This also requires parent to pin children to its origin.
#[test]
fn frame_child_pinned_to_parent_origin() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(frame(40, 20).mark(child))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [0., 0., 40., 20.]);
    });
}

/// Test child frame relative-sized to parent take and give sizes.
///
/// This also requires parent to pin children to its origin.
#[test]
fn frame_child_relative_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            parent => parent_ref,
            child => child_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            frame(240, 120)
                .mark(parent)
                .child(frame(0.5.tw(parent_ref), 0.5.gh(parent_ref)).mark(child))
                .lower(&mut cx);
        });
        let nodes = [parent_ref, child_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [parent, child] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(parent => [0., 0., 240., 120.]);
        assert_matches_aabb!(child => [0., 0., 120., 60.]);
    });
}

/// Test that metrics of the host scale scene and physical lengths, but not
/// pixels.
#[test]
fn frame_uses_host_scene_metrics() {
    let host = LayoutHost {
        scene_metrics: SceneMetrics {
            scene_scale: SceneScale(2.),
            ppi: Ppi(100.),
        },
        ..LayoutHost::default()
    };
    host.scope(|mut pass, mut effects: NoEffects| {
        markers!(pass;
            scaled => scaled_ref,
            pixels => pixels_ref,
        );
        pass.cx(&mut effects, |mut cx| {
            let scaled = frame(40.su(), 3.in_()).mark(scaled);
            let pixels = frame(40.px(), 20.px()).mark(pixels);
            (scaled, pixels).lower(&mut cx);
        });
        let nodes = [scaled_ref, pixels_ref].map(|m| pass.marked_node(m).expect("node"));
        let layout = pass.finalize(effects).expect("layout");
        let [scaled, pixels] = nodes.map(|id| layout.get(id));
        assert_matches_aabb!(scaled => [0., 0., 80., 300.]);
        assert_matches_aabb!(pixels => [0., 0., 40., 20.]);
    });
}
