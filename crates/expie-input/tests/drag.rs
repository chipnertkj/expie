//! Verify which area a drag belongs to, and when it starts.

mod common;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{
    Areas, InputBinding, InputDialect, InputSettings, InputState, Modifiers, term_prelude::*,
};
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
    /// The knob was dragged by a horizontal distance, with whether this was the
    /// first and the last event.
    Knob(f64, bool, bool),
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
        let knob = knob.on_drag(|drag| Msg::Knob(drag.delta.x, drag.first, drag.last));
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
/// Returns the effect of each movement, and of the release.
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
    (moves, host.input.release_pointer(&areas, &bindings))
}

#[test]
fn drags_stay_with_the_area_that_was_pressed() {
    let fader = |delta| Some(Msg::Fader(delta));
    let moves = [fader(5.), fader(65.), None];
    assert_eq!(drag(10., [15., 80., 80.]), (moves, fader(0.)));
    let moves = [fader(490.), fader(-490.)];
    assert_eq!(drag(10., [500., 10.]), (moves, fader(0.)));
}

#[test]
fn small_movement_is_still_a_click() {
    assert_eq!(drag(10., [12.]), ([None], Some(Msg::Reset)));
    let moves = [None, Some(Msg::Fader(5.))];
    assert_eq!(drag(10., [12., 15.]), (moves, Some(Msg::Fader(0.))));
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
    let (moves, _) = drag_with(settings, 10., [25., 35.]);
    assert_eq!(moves, [None, Some(Msg::Fader(25.))]);
}

#[test]
fn areas_can_have_their_own_threshold() {
    let (moves, _) = drag(110., [111.]);
    assert_eq!(moves, [Some(Msg::Knob(1., true, false))]);
    assert_eq!(drag(110., [110.]), ([None], Some(Msg::KnobReset)));
    assert_eq!(drag(10., [11.]), ([None], Some(Msg::Reset)));
}

#[test]
fn first_and_last_events_are_marked() {
    let knob = |delta, first, last| Some(Msg::Knob(delta, first, last));
    let moves = [knob(5., true, false), knob(3., false, false)];
    assert_eq!(drag(110., [115., 118.]), (moves, knob(0., false, true)));
}

#[test]
fn release_includes_movement_since_the_last_frame() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host, false);
    let input = &mut host.input;
    input.move_pointer(&areas, Some((110., 10.).into()));
    input.press_pointer();
    input.move_pointer(&areas, Some((120., 10.).into()));
    let last = input.release_pointer(&areas, &bindings);
    assert_eq!(last, Some(Msg::Knob(10., true, true)));
    assert_eq!(input.release_pointer(&areas, &bindings), None);
}

#[test]
fn drags_end_outside_of_the_window() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host, false);
    let input = &mut host.input;
    input.move_pointer(&areas, Some((110., 10.).into()));
    input.press_pointer();
    input.move_pointer(&areas, Some((120., 10.).into()));
    let first = input.drag_pointer(&areas, &bindings);
    assert_eq!(first, Some(Msg::Knob(10., true, false)));
    input.move_pointer(&areas, None);
    let last = input.release_pointer(&areas, &bindings);
    assert_eq!(last, Some(Msg::Knob(0., false, true)));
}

#[test]
fn events_include_modifier_keys() {
    let mut host = TestHost::default();
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<InputDialect, _>| {
        let area = area(|_| ()).on_drag(|drag| drag.modifiers);
        let area = area.on(|click: &Click| click.modifiers);
        pass.cx(&mut effects, |mut cx| {
            frame(50, 50).child(area).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    });
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let input = &mut host.input;
    input.move_pointer(&areas, Some((10., 10.).into()));
    input.press_pointer();
    input.modifiers = shift;
    let clicked = input.release_pointer(&areas, &bindings);
    assert_eq!(clicked, Some(shift));
    input.press_pointer();
    input.move_pointer(&areas, Some((20., 10.).into()));
    let dragged = input.drag_pointer(&areas, &bindings);
    assert_eq!(dragged, Some(shift));
    input.modifiers = Modifiers::default();
    let last = input.release_pointer(&areas, &bindings);
    assert_eq!(last, Some(Modifiers::default()));
}
