//! Verify that groups affect only the paints and regions inside of them.

mod common;

use std::panic::Location;

use common::{TestHost, TestStore, assert_scene_eq, render};
use expie_elab::{EffectDialect, Host, PassCx, StableId, Term, trait_prelude::*};
use expie_layout::term_prelude::*;
use expie_paint::{
    PaintPass, Scene,
    kurbo::{Affine, Point, Rect},
    peniko::{BlendMode, Color, Fill, color::palette::css},
    shape::Shape,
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

/// Opacity applies to the group as a whole and can be nested with clips.
#[test]
fn opacity_groups_nested_paints() {
    let scene = render!(frame(240, 120).child((
        opacity(0.5).child((
            full().fill(css::RED),
            clip(full()).child(frame(40, 20).child(full().fill(css::BLUE))),
        )),
        full().fill(css::LIME),
    )))
    .expect("scene");
    assert_scene_eq(&scene, |scene| {
        let blend = BlendMode::default();
        let unclipped = Rect::new(-1e6, -1e6, 1e6, 1e6);
        scene.push_layer(Fill::NonZero, blend, 0.5, Affine::IDENTITY, &unclipped);
        draw_box(scene, css::RED, ROOT);
        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &ROOT);
        draw_box(scene, css::BLUE, Rect::new(0., 0., 40., 20.));
        scene.pop_layer();
        scene.pop_layer();
        draw_box(scene, css::LIME, ROOT);
    });
}

/// Opacity does not use the area of the surrounding term, so it can be a root.
#[test]
fn opacity_needs_no_area() {
    let scene = render!(opacity(0.5).child(frame(40, 20).child(full().fill(css::RED))));
    assert!(scene.is_ok());
}

/// Term that adds a region with its own identity.
struct Region<S>(S);

impl<'id, H, D, E, S> Term<'id, H, D, E> for Region<S>
where
    H: Host<Store<'id> = TestStore<'id>>,
    D: EffectDialect,
    S: Shape<'id>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>) {
        let Self(shape) = self;
        let (node, id) = (cx.target_node(), cx.stable_id());
        cx.push_region(node, id, shape, Location::caller());
    }
}

/// Get the regions at each position, numbered in the order they were added.
macro_rules! regions_at {
    ($term:expr, $positions:expr) => {{
        let host = TestHost::default();
        render!(host, |pass| $term).expect("scene");
        let regions = host.regions.take();
        // The first position is expected to be inside of all regions.
        let mut all: Vec<StableId> = regions.at($positions[0].into()).collect();
        all.reverse();
        let index = |id| all.iter().position(|other| *other == id).expect("region");
        $positions.map(|position: (f64, f64)| {
            let at = regions.at(Point::from(position));
            at.map(index).collect::<Vec<_>>()
        })
    }};
}

/// Regions added later are on top, no matter how deep they are.
#[test]
fn regions_are_found_from_the_top() {
    let found = regions_at!(
        frame(240, 120).child((
            Region(full()),
            frame(100, 100).child(Region(full())),
            frame(40, 20).child(Region(full())),
        )),
        [(10., 10.), (60., 60.), (200., 60.), (300., 60.)]
    );
    assert_eq!(found, [vec![2, 1, 0], vec![1, 0], vec![0], vec![]]);
}

/// Corners that are cut off do not belong to a region.
#[test]
fn regions_follow_their_shape() {
    let found = regions_at!(
        frame(100, 100).child((Region(full()), Region(rounded(50)))),
        [(50., 50.), (5., 5.)]
    );
    assert_eq!(found, [vec![1, 0], vec![0]]);
}

/// Regions are visible only inside of all clips around them.
#[test]
fn clips_limit_regions() {
    let found = regions_at!(
        frame(240, 120).child((
            Region(full()),
            clip(rounded(60)).child(frame(100, 100).child((
                Region(full()),
                opacity(0.5).child(clip(full()).child(frame(240, 40).child(Region(full())))),
            ))),
            Region(full()),
        )),
        [(60., 30.), (2., 2.), (150., 30.)]
    );
    assert_eq!(found, [vec![3, 2, 1, 0], vec![3, 0], vec![3, 0]]);
}
