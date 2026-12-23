//! Verify that groups affect only the paints inside of them.

mod common;

use common::{assert_scene_eq, render};
use expie_elab::trait_prelude::*;
use expie_layout::term_prelude::*;
use expie_paint::{
    Scene,
    kurbo::{Affine, Rect},
    peniko::{Color, Fill, color::palette::css},
    term_prelude::*,
};

/// Whole area of the root term in these tests.
const ROOT: Rect = Rect::new(0., 0., 240., 120.);

/// Fill a box with a solid color.
fn draw_box(scene: &mut Scene, color: Color, rect: Rect) {
    scene.fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect);
}

/// Clips use the surrounding term, cover nested paints and end after the child.
#[test]
fn clip_covers_only_its_child() {
    let scene = render!(frame(240, 120).child((
        clip(rounded(10)).child((
            full().fill(css::RED),
            frame(40, 20).child(full().fill(css::BLUE)),
        )),
        full().fill(css::LIME),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let path = ROOT.to_rounded_rect(10.);
        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &path);
        draw_box(scene, css::RED, ROOT);
        draw_box(scene, css::BLUE, Rect::new(0., 0., 40., 20.));
        scene.pop_layer();
        draw_box(scene, css::LIME, ROOT);
    });
}

/// Clips do not change how their child is placed.
#[test]
fn clip_keeps_layout() {
    let scene = render!(
        frame(240, 120)
            .child(align().child(clip(full()).child(frame(40, 20).child(full().fill(css::RED)))))
    )
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &ROOT);
        draw_box(scene, css::RED, Rect::new(100., 50., 140., 70.));
        scene.pop_layer();
    });
}
