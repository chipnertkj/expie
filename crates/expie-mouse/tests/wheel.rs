//! Verify which area an event of the mouse wheel belongs to.

mod common;

use std::time::Duration;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Modifiers, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{
    MouseDialect, MouseInput, MouseInputKind, MouseResponse, WheelDelta, term_prelude::*,
};

/// Message of the test tree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The mouse wheel was turned over the knob.
    Turn(WheelDelta),
    /// The mouse wheel was turned over the panel.
    Scroll(WheelDelta),
}

#[test]
fn wheel_is_handled_by_the_nearest_area() {
    let mut host = TestHost::default();
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
        let knob = area(area(())).on_mouse_wheel(|wheel| Msg::Turn(wheel.delta));
        let knob = Array::horizontal().child(frame(50, 50).child(knob));
        let panel = area(knob).on_mouse_wheel(|wheel| Msg::Scroll(wheel.delta));
        pass.cx(&mut effects, |mut cx| {
            frame(100, 50).child(panel).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    });
    let delta = WheelDelta::Steps((0., 1.).into());
    let mut wheel = |x: f64| {
        let input = MouseInput {
            kind: MouseInputKind::Wheel(delta, (x, 10.).into()),
            modifiers: Modifiers::default(),
            time: Duration::ZERO,
        };
        let MouseResponse { effects, redraw } = host.mouse.handle(input, &areas, &bindings);
        (effects, redraw)
    };
    assert_eq!(wheel(10.), (vec![Msg::Turn(delta)], true));
    assert_eq!(wheel(60.), (vec![Msg::Scroll(delta)], true));
    assert_eq!(wheel(200.), (vec![], true));
    assert_eq!(wheel(200.), (vec![], false));
}
