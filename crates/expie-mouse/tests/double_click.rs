//! Verify when two clicks become a double click.

mod common;

use std::time::Duration;

use common::{TestHost, TestMouse};
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{MouseBinding, MouseDialect, term_prelude::*};

/// Message of the test tree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The clip was clicked.
    Select,
    /// The clip was clicked twice.
    Open,
    /// The clip was dragged.
    Move,
    /// The mute button of the clip was clicked.
    Mute,
}

/// Build a clip that is 100 pixels wide, with a mute button on its left half.
fn build(host: &TestHost) -> (Areas, Vec<MouseBinding<Msg>>) {
    host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
        let mute = area().on_mouse_click(Msg::Mute);
        let clip = area()
            .contents(|()| Array::horizontal().child(frame(50, 50).child(mute)))
            .on_mouse_click(Msg::Select)
            .on_mouse_double_click(Msg::Open)
            .on_mouse_drag(|_| Msg::Move);
        pass.cx(&mut effects, |mut cx| {
            frame(100, 50).child(clip).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    })
}

/// Clicks a test tree at chosen times.
struct Clicker {
    /// The mouse being tested.
    mouse: TestMouse,
    /// Areas of the tree.
    areas: Areas,
    /// Handlers of the tree.
    bindings: Vec<MouseBinding<Msg>>,
}

impl Clicker {
    /// Build the tree.
    fn new() -> Self {
        let TestHost { mouse, .. } = TestHost::default();
        let (areas, bindings) = build(&TestHost::default());
        Self {
            mouse,
            areas,
            bindings,
        }
    }

    /// Click the main button after a number of milliseconds since the start.
    fn click(&mut self, time: u64, x: f64) -> Vec<Msg> {
        self.click_with(MouseButton::Main, time, x)
    }

    /// Click a button after a number of milliseconds since the start.
    fn click_with(&mut self, button: MouseButton, time: u64, x: f64) -> Vec<Msg> {
        self.press(button, time, x);
        self.mouse.release(button, &self.areas, &self.bindings)
    }

    /// Press a button after a number of milliseconds since the start.
    fn press(&mut self, button: MouseButton, time: u64, x: f64) {
        self.mouse.time = Duration::from_millis(time);
        self.mouse.move_to(&self.areas, Some((x, 10.).into()));
        assert_eq!(self.mouse.press(button, &self.areas, &self.bindings), None);
    }
}

#[test]
fn every_second_quick_click_is_a_double_click() {
    let mut clicker = Clicker::new();
    let clicks = [0, 200, 400, 600].map(|time| clicker.click(time, 60.));
    assert_eq!(
        clicks,
        [[Msg::Select], [Msg::Open], [Msg::Select], [Msg::Open]]
    );
}

#[test]
fn slow_or_distant_clicks_are_separate() {
    let mut clicker = Clicker::new();
    assert_eq!(clicker.click(0, 60.), [Msg::Select]);
    assert_eq!(clicker.click(501, 60.), [Msg::Select]);
    assert_eq!(clicker.click(600, 80.), [Msg::Select]);
    assert_eq!(clicker.click(700, 81.), [Msg::Open]);
}

#[test]
fn other_presses_come_between_clicks() {
    let mut clicker = Clicker::new();
    assert_eq!(clicker.click(0, 60.), [Msg::Select]);
    assert_eq!(clicker.click_with(MouseButton::Secondary, 100, 60.), []);
    assert_eq!(clicker.click(200, 60.), [Msg::Select]);
    clicker.press(MouseButton::Main, 300, 60.);
    clicker
        .mouse
        .move_to(&clicker.areas, Some((90., 10.).into()));
    assert_eq!(
        clicker.mouse.drag(&clicker.areas, &clicker.bindings),
        Some(Msg::Move)
    );
    clicker
        .mouse
        .move_to(&clicker.areas, Some((60., 10.).into()));
    let main = MouseButton::Main;
    let released = clicker
        .mouse
        .release(main, &clicker.areas, &clicker.bindings);
    assert_eq!(released, [Msg::Move]);
    assert_eq!(clicker.click(400, 60.), [Msg::Select]);
}

#[test]
fn areas_without_double_clicks_receive_every_click() {
    let mut clicker = Clicker::new();
    let clicks = [0, 100, 200].map(|time| clicker.click(time, 10.));
    assert_eq!(clicks, [[Msg::Mute]; 3]);
}
