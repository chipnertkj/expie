//! Verify that paints are drawn using the area of their layout term.

mod common;

use std::assert_matches;

use common::{assert_scene_eq, render};
use expie_elab::trait_prelude::*;
use expie_layout::term_prelude::*;
use expie_paint::{
    error::{PaintError, PaintErrorKind},
    kurbo::{Affine, Rect},
    peniko::{Fill, Gradient, color::palette::css},
    term_prelude::*,
};

/// Paints use the surrounding term and are drawn in the order of the tree.
#[test]
fn fill_uses_surrounding_term_in_tree_order() {
    let scene = render!(frame(240, 120).child((
        full().fill(css::RED),
        align().child(frame(40, 20).child(full().fill(css::BLUE))),
        full().fill(css::LIME),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let mut fill = |color, rect: Rect| {
            let brush_transform = Affine::translate(rect.origin().to_vec2());
            let rule = Fill::NonZero;
            scene.fill(rule, Affine::IDENTITY, color, Some(brush_transform), &rect);
        };
        fill(css::RED, Rect::new(0., 0., 240., 120.));
        fill(css::BLUE, Rect::new(100., 50., 140., 70.));
        fill(css::LIME, Rect::new(0., 0., 240., 120.));
    });
}

/// Gradients move along with the term.
#[test]
fn gradient_is_relative_to_term() {
    let gradient = Gradient::new_linear((0., 0.), (40., 0.)).with_stops([css::RED, css::BLUE]);
    let scene = render!(
        frame(240, 120).child(align().child(frame(40, 20).child(full().fill(gradient.clone()))))
    )
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let rect = Rect::new(100., 50., 140., 70.);
        let transform = Some(Affine::translate((100., 50.)));
        scene.fill(Fill::NonZero, Affine::IDENTITY, &gradient, transform, &rect);
    });
}

/// Without a layout term there is no area to paint.
#[test]
fn paint_outside_of_layout_fails() {
    let error = render!(full().fill(css::RED))
        .map(|_| ())
        .expect_err("error");
    assert_matches!(
        error,
        PaintError {
            kind: PaintErrorKind::NoArea,
            ..
        }
    );
    // The error points at the paint in this file.
    assert!(error.to_string().contains(file!()));
}
