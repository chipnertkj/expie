//! Placement of images.

mod common;

use common::{TestHost, assert_scene_eq, render};
use expie_elab::trait_prelude::*;
use expie_layout::{
    primitive::unit::{SceneMetrics, SceneScale},
    term_prelude::*,
};
use expie_paint::{
    Scene,
    image::Scaling,
    kurbo::{Affine, Rect},
    peniko::{Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality},
    term_prelude::*,
};

/// Build an opaque image of the given size.
fn sample(width: u32, height: u32) -> ImageData {
    let format = ImageFormat::Rgba8;
    let bytes = format.size_in_bytes(width, height).expect("small image");
    ImageData {
        data: vec![255; bytes].into(),
        format,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
    }
}

/// Check that an image is the only paint, drawn over `visible` using
/// `transform`.
#[track_caller]
fn assert_placed(scene: &Scene, image: &ImageData, visible: Rect, transform: Affine) {
    assert_scene_eq(scene, |scene| {
        let brush = ImageBrush::new(image.clone());
        let (rule, id) = (Fill::NonZero, Affine::IDENTITY);
        scene.fill(rule, id, &brush, Some(transform), &visible);
    });
}

/// Images take one scene unit for each pixel, and push their siblings.
#[test]
fn takes_size_of_image() {
    let data = sample(40, 20);
    let host = TestHost {
        scene_metrics: SceneMetrics {
            scene_scale: SceneScale(2.),
            ..SceneMetrics::default()
        },
        ..TestHost::default()
    };
    let scene = render!(host, |_pass| Array::horizontal()
        .child((frame(10, 5), image(data.clone()))));
    let transform = Affine::scale(2.).then_translate((20., 0.).into());
    let visible = Rect::new(20., 0., 100., 40.);
    assert_placed(&scene.expect("scene"), &data, visible, transform);
}

/// Images that fill the parent are placed in its center.
#[test]
fn fits_image_into_parent() {
    let data = sample(40, 20);
    let whole = Rect::new(0., 0., 100., 100.);
    let scene = render!(frame(100, 100).child(image(data.clone()).stretch()));
    let transform = Affine::scale_non_uniform(2.5, 5.);
    assert_placed(&scene.expect("scene"), &data, whole, transform);

    let scene = render!(frame(100, 100).child(image(data.clone()).contain()));
    let transform = Affine::scale(2.5).then_translate((0., 25.).into());
    let visible = Rect::new(0., 25., 100., 75.);
    assert_placed(&scene.expect("scene"), &data, visible, transform);

    let scene = render!(frame(100, 100).child(image(data.clone()).cover()));
    let transform = Affine::scale(5.).then_translate((-50., 0.).into());
    assert_placed(&scene.expect("scene"), &data, whole, transform);
}

#[test]
fn scaling_is_used_for_drawing() {
    let data = sample(4, 4);
    let scene = render!(image(data.clone()).scaling(Scaling::Nearest));
    assert_scene_eq(&scene.expect("scene"), |scene| {
        let brush = ImageBrush::new(data.clone()).with_quality(ImageQuality::Low);
        let (rule, id) = (Fill::NonZero, Affine::IDENTITY);
        scene.fill(rule, id, &brush, Some(id), &Rect::new(0., 0., 4., 4.));
    });
}

#[test]
fn empty_image_draws_nothing() {
    for data in [sample(0, 20), sample(0, 0)] {
        let scene = render!(frame(100, 100).child((
            image(data.clone()),
            image(data.clone()).contain(),
            frame(0, 10).child(image(sample(4, 4)).cover()),
        )));
        assert_scene_eq(&scene.expect("scene"), |_| {});
    }
}
