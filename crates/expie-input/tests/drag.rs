//! Verify which area a drag belongs to, and when it starts.

mod common;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, InputBinding, InputDialect, InputSettings, InputState, term_prelude::*};
use expie_layout::term_prelude::*;

/// Message of the test tree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The fader was dragged by a horizontal distance.
    Fader(f64),
    /// The fader was clicked.
    Reset,
    /// The button next to the fader was clicked.
    Button,
    /// The knob was dragged by a horizontal distance.
    Knob(f64),
    /// The knob was clicked.
    KnobReset,
}

/// Build a fader, a button and a knob without a drag threshold, each 50 pixels
/// wide.
///
/// The handle inside of the fader is a separate area that can be left out.
fn build(host: &TestHost, handle: bool) -> (Areas, Vec<InputBinding<Msg>>) {
    host.scope(|mut pass, mut effects: Effects<InputDialect, Msg>| {
        let handle = handle.then(|| area(|_| ()));
        let fader =
            area(|_| Array::horizontal().child(handle.map(|area| frame(50, 50).child(area))));
        let fader = fader.on_drag(|drag| Msg::Fader(drag.delta.x));
        let fader = frame(50, 50).child(fader.on_click(Msg::Reset));
        let button = frame(50, 50).child(area(|_| ()).on_click(Msg::Button));
        let knob = area(|_| ()).with(DragThreshold(0.));
        let knob = knob.on_drag(|drag| Msg::Knob(drag.delta.x));
        let knob = frame(50, 50).child(knob.on_click(Msg::KnobReset));
        pass.cx(&mut effects, |mut cx| {
            let row = Array::horizontal().child((fader, button, knob));
            frame(200, 50).child(row).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    })
}

/// Call [`drag_with`] using default settings.
fn drag<const N: usize>(from: f64, to: [f64; N]) -> ([Option<Msg>; N], Option<Msg>) {
    drag_with(InputSettings::default(), from, to)
}

/// Press the pointer at one position, and release it after moving to others.
///
/// Returns the effect of each movement, and of the click.
fn drag_with<const N: usize>(
    settings: InputSettings,
    from: f64,
    to: [f64; N],
) -> ([Option<Msg>; N], Option<Msg>) {
    let input = InputState::new(settings);
    let mut host = TestHost { input };
    let (areas, _) = build(&host, true);
    host.input.move_pointer(&areas, Some((from, 10.).into()));
    host.input.press_pointer();
    // The handle that was pressed is gone in later passes.
    let (areas, bindings) = build(&host, false);
    let moves = to.map(|x| {
        host.input.move_pointer(&areas, Some((x, 10.).into()));
        host.input.drag_pointer(&areas, &bindings)
    });
    let click = host.input.release_pointer();
    let click = click.and_then(|(area, click)| areas.send(&bindings, area, &click));
    (moves, click)
}

#[test]
fn drags_stay_with_the_area_that_was_pressed() {
    let fader = |delta| Some(Msg::Fader(delta));
    assert_eq!(
        drag(10., [15., 80., 80.]),
        ([fader(5.), fader(65.), None], None)
    );
    assert_eq!(drag(10., [500., 10.]), ([fader(490.), fader(-490.)], None));
}

#[test]
fn small_movement_is_still_a_click() {
    assert_eq!(drag(10., [12.]), ([None], Some(Msg::Reset)));
    assert_eq!(drag(10., [12., 15.]), ([None, Some(Msg::Fader(5.))], None));
}

#[test]
fn areas_that_ignore_drags_are_clicked_after_any_movement() {
    assert_eq!(drag(60., [90.]), ([None], Some(Msg::Button)));
    assert_eq!(drag(60., [10.]), ([None], None));
}

#[test]
fn settings_decide_when_a_drag_starts() {
    let settings = InputSettings {
        drag_threshold: 20.,
    };
    let moves = [None, Some(Msg::Fader(25.))];
    assert_eq!(drag_with(settings, 10., [25., 35.]), (moves, None));
}

#[test]
fn areas_can_have_their_own_threshold() {
    assert_eq!(drag(110., [111.]), ([Some(Msg::Knob(1.))], None));
    assert_eq!(drag(110., [110.]), ([None], Some(Msg::KnobReset)));
    assert_eq!(drag(10., [11.]), ([None], Some(Msg::Reset)));
}
