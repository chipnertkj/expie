//! Verify that paints are drawn using the area of their layout term.

mod common;

use std::assert_matches;

use common::{TestHost, assert_scene_eq, render};
use expie_elab::{markers, trait_prelude::*};
use expie_layout::term_prelude::*;
use expie_paint::{
    Scene,
    error::{PaintError, PaintErrorKind},
    kurbo::{Affine, Cap, Join, Line, Rect, Shape, Stroke},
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
            let rule = Fill::NonZero;
            scene.fill(rule, Affine::IDENTITY, color, None, &rect);
        };
        fill(css::RED, Rect::new(0., 0., 240., 120.));
        fill(css::BLUE, Rect::new(100., 50., 140., 70.));
        fill(css::LIME, Rect::new(0., 0., 240., 120.));
    });
}

/// `full` covers the whole term, while `content` leaves out the inset edges.
#[test]
fn content_excludes_inset() {
    let scene = render!(
        frame(240, 120)
            .child(Inset::uniform(10).child((full().fill(css::RED), content().fill(css::BLUE))))
    )
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let rule = Fill::NonZero;
        let id = Affine::IDENTITY;
        scene.fill(rule, id, css::RED, None, &Rect::new(0., 0., 240., 120.));
        scene.fill(rule, id, css::BLUE, None, &Rect::new(10., 10., 230., 110.));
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

/// Draw a blue stroke with sharp corners.
fn draw_stroke(scene: &mut Scene, width: f64, path: &impl Shape) {
    let style = Stroke::new(width)
        .with_join(Join::Miter)
        .with_caps(Cap::Butt);
    scene.stroke(&style, Affine::IDENTITY, css::BLUE, None, path);
}

/// Strokes of boxes stay inside of the box and are drawn over the fill.
#[test]
fn box_stroke_is_inside_of_box() {
    let scene = render!(frame(240, 120).child((
        full().stroke(css::BLUE, 4).fill(css::RED),
        rounded(10).stroke(css::BLUE, 4),
        rounded(1).stroke(css::BLUE, 4),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let rule = Fill::NonZero;
        let rect = Rect::new(0., 0., 240., 120.);
        scene.fill(rule, Affine::IDENTITY, css::RED, None, &rect);
        let rect = Rect::new(2., 2., 238., 118.);
        draw_stroke(scene, 4., &rect);
        draw_stroke(scene, 4., &rect.to_rounded_rect(8.));
        draw_stroke(scene, 4., &rect.to_rounded_rect(0.));
    });
}

/// Strokes that are too wide fill the box, and ones without width are skipped.
#[test]
fn box_stroke_width_is_limited() {
    let scene = render!(frame(240, 120).child((
        full().stroke(css::BLUE, 500),
        full().stroke(css::BLUE, 0),
        full().stroke(css::BLUE, -4),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        draw_stroke(scene, 60., &Rect::new(30., 30., 210., 90.));
    });
}

/// Lines connect marked terms and are centered on them.
#[test]
fn line_connects_marked_terms() {
    let scene = render!(TestHost::default(), |pass| {
        markers!(pass; from => from_ref, to => to_ref);
        frame(240, 120).child((
            line(from_ref, to_ref).stroke(css::BLUE, 4),
            frame(40, 20).mark(from),
            align().child(point(to)),
        ))
    })
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        draw_stroke(scene, 4., &Line::new((20., 10.), (120., 60.)));
    });
}

/// Caps and joins can be set before or after the stroke.
#[test]
fn stroke_uses_cap_and_join() {
    let scene = render!(
        frame(240, 120).child((
            full()
                .stroke(css::BLUE, 4)
                .cap(Cap::Round)
                .join(Join::Bevel),
            Paint::new(full())
                .join(Join::Bevel)
                .cap(Cap::Round)
                .stroke(css::BLUE, 4),
        ))
    )
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let style = Stroke::new(4.).with_caps(Cap::Round).with_join(Join::Bevel);
        let rect = Rect::new(2., 2., 238., 118.);
        for _ in 0..2 {
            scene.stroke(&style, Affine::IDENTITY, css::BLUE, None, &rect);
        }
    });
}

/// Dashes are layout lengths, and patterns without any length are solid.
#[test]
fn stroke_is_split_into_dashes() {
    let scene = render!(TestHost::default(), |pass| {
        markers!(pass; root => root_ref);
        frame(240, 120).mark(root).child((
            full().stroke(css::BLUE, 4).dash(0.05.tw(root_ref), 6),
            full().stroke(css::BLUE, 4).dash(0, 0),
            full().stroke(css::BLUE, 4).dash(-8, 0.001),
        ))
    })
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let rect = Rect::new(2., 2., 238., 118.);
        let on = f64::from(0.05_f32 * 240.);
        // The closest fit is 13 dashes for 236 pixels, and 6 for 116.
        let sides = [(236., 13_u8), (116., 6)].map(|(length, count)| {
            let period = length / f64::from(count);
            std::iter::repeat_n([on, period - on], count.into())
        });
        let dashes = sides.into_iter().flatten().flatten();
        let style = Stroke::new(4.)
            .with_join(Join::Miter)
            .with_caps(Cap::Butt)
            .with_dashes(on / 2., dashes);
        scene.stroke(&style, Affine::IDENTITY, css::BLUE, None, &rect);
        draw_stroke(scene, 4., &rect);
        draw_stroke(scene, 4., &rect);
    });
}

/// Dashes without any length still have caps, which make them into dots.
#[test]
fn empty_dashes_are_visible() {
    let scene =
        render!(frame(240, 120).child(full().stroke(css::BLUE, 4).cap(Cap::Round).dash(0, 8)))
            .expect("scene");
    // Paths of the box are 236 and 116 long.
    let dots = (236. + 116.) * 2. / 8.;
    assert!(f64::from(scene.encoding().n_path_segments) >= dots - 1.);
}
