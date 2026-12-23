//! Verify that lengths in paints are resolved like the ones in layout.

mod common;

use std::assert_matches;

use common::{TestHost, assert_scene_eq, render};
use expie_elab::{markers, trait_prelude::*};
use expie_layout::{
    primitive::{
        infer,
        unit::{Ppi, SceneMetrics, SceneScale},
    },
    term_prelude::*,
};
use expie_paint::{
    Scene,
    error::PaintErrorKind,
    kurbo::{Affine, Rect},
    peniko::{Fill, color::palette::css},
    term_prelude::*,
};

/// Draw a red rounded box at the origin.
fn draw_rounded(scene: &mut Scene, width: f64, height: f64, radius: f64) {
    let path = Rect::new(0., 0., width, height).to_rounded_rect(radius);
    scene.fill(Fill::NonZero, Affine::IDENTITY, css::RED, None, &path);
}

/// Scene units, physical units and pixels follow the metrics of the host.
#[test]
fn lengths_use_scene_metrics() {
    let scene_metrics = SceneMetrics {
        scene_scale: SceneScale(2.),
        ppi: Ppi(100.),
    };
    let host = TestHost {
        scene_metrics,
        ..TestHost::default()
    };
    let scene = render!(host, |pass| frame(120, 60).child((
        rounded(8.su()).fill(css::RED),
        rounded(8.px()).fill(css::RED),
        rounded(0.25.in_()).fill(css::RED),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        for radius in [16., 8., 25.] {
            draw_rounded(scene, 240., 120., radius);
        }
    });
}

/// Lengths may refer to other terms, including ones that come later.
#[test]
fn lengths_use_marked_terms() {
    let scene = render!(TestHost::default(), |pass| {
        markers!(pass; other => other_ref);
        frame(240, 120).child((
            rounded(0.5.tw(other_ref)).fill(css::RED),
            frame(40, 20).mark(other),
        ))
    })
    .expect("scene");
    assert_scene_eq(&scene, |scene| draw_rounded(scene, 240., 120., 20.));
}

/// Lengths that have no value are reported.
#[test]
fn unresolvable_lengths_fail() {
    let error = render!(frame(240, 120).child(rounded(infer()).fill(css::RED)));
    let error = error.map(|_| ()).expect_err("error");
    assert_matches!(error.kind, PaintErrorKind::Infer);

    let error = render!(TestHost::default(), |pass| {
        markers!(pass; _unused => unused_ref);
        frame(240, 120).child(rounded(1.tw(unused_ref)).fill(css::RED))
    });
    let error = error.map(|_| ()).expect_err("error");
    assert_matches!(error.kind, PaintErrorKind::UnknownNode);
}
