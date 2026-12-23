//! Size of text.

mod common;

use common::{TestHost, render};
use expie_elab::trait_prelude::*;
use expie_layout::primitive::unit::{SceneMetrics, SceneScale};
use expie_text::{term::Text, term_prelude::*};

/// Get the width and height of a text.
fn measure(text: Text<'_>) -> [f64; 2] {
    measure_with(SceneMetrics::default(), text)
}

/// Get the width and height of a text using the given metrics.
fn measure_with(scene_metrics: SceneMetrics, text: Text<'_>) -> [f64; 2] {
    let Text {
        content, location, ..
    } = text;
    let host = TestHost {
        scene_metrics,
        ..TestHost::default()
    };
    let output = render!(host, |_pass| Text {
        content,
        location,
        marker: None,
    });
    let root = output.areas[0];
    [root.width(), root.height()]
}

#[test]
fn takes_size_of_text() {
    let [width, height] = measure(text("hello"));
    assert!(width > 0. && height >= 16.);
    let [longer, same_height] = measure(text("hello hello"));
    assert!(longer > width);
    assert_eq!(same_height, height);
    let [narrow, two_lines] = measure(text("hello\nhello"));
    assert_eq!(narrow, width);
    assert_eq!(two_lines, height * 2.);
}

#[test]
fn size_is_scaled() {
    let double = SceneMetrics {
        scene_scale: SceneScale(2.),
        ..SceneMetrics::default()
    };
    let [width, height] = measure(text("hello"));
    let [double_width, double_height] = measure_with(double, text("hello"));
    assert!(double_width > width && double_height > height);
}
