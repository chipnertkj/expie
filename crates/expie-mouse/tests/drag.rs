//! Verify which area a drag belongs to, and when it starts.

mod common;

use common::{TestHost, TestMouse};
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, Modifiers, term_prelude::*};
use expie_layout::{
    primitive::unit::{SceneMetrics, SceneScale},
    term_prelude::*,
};
use expie_mouse::{MouseBinding, MouseDialect, MouseSettings, event::MouseButton, term_prelude::*};
use expie_paint::kurbo::Rect;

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
fn build(host: &TestHost, handle: bool) -> (Areas, Vec<MouseBinding<Msg>>) {
    host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
        let handle = handle.then(area);
        let fader = area()
            .contents(|()| Array::horizontal().child(handle.map(|area| frame(50, 50).child(area))));
        let fader = fader.on_mouse_drag(|drag| {
            assert_eq!(drag.area, Rect::new(0., 0., 50., 50.));
            Msg::Fader(drag.delta.x)
        });
        let fader = frame(50, 50).child(fader.on_mouse_click(Msg::Reset));
        let button = frame(50, 50).child(area().on_mouse_click(Msg::Button));
        let knob = area().with(MouseDragThreshold(0.));
        let knob = knob.on_mouse_drag(|drag| Msg::Knob(drag.delta.x, drag.first, drag.last));
        let knob = frame(50, 50).child(knob.on_mouse_click(Msg::KnobReset));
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
    drag_with(MouseSettings::default(), from, to)
}

/// Press the mouse at one position, and release it after moving to others.
///
/// Returns the effect of each movement, and of the release.
fn drag_with<const N: usize>(
    settings: MouseSettings,
    from: f64,
    to: [f64; N],
) -> ([Option<Msg>; N], Option<Msg>) {
    let mouse = TestMouse::new(settings);
    let mut host = TestHost {
        mouse,
        ..TestHost::default()
    };
    let (areas, bindings) = build(&host, true);
    host.mouse.move_to(&areas, Some((from, 10.).into()));
    host.mouse.press(MouseButton::Main, &areas, &bindings);
    // The handle that was pressed is gone in later passes.
    let (areas, bindings) = build(&host, false);
    let moves = to.map(|x| {
        host.mouse.move_to(&areas, Some((x, 10.).into()));
        host.mouse.drag(&areas, &bindings)
    });
    let mut last = host.mouse.release(MouseButton::Main, &areas, &bindings);
    (moves, last.pop())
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
    let settings = MouseSettings {
        drag_threshold: 20.,
        ..MouseSettings::default()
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
fn events_use_scene_units() {
    let mut host = TestHost {
        scene_metrics: SceneMetrics {
            scene_scale: SceneScale(2.),
            ..SceneMetrics::default()
        },
        ..TestHost::default()
    };
    let (areas, bindings) = build(&host, false);
    let mouse = &mut host.mouse;
    // The fader takes the first 100 pixels, and the drag threshold is 8 pixels.
    mouse.move_to(&areas, Some((90., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((96., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), None);
    mouse.move_to(&areas, Some((110., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), Some(Msg::Fader(10.)));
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
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((110., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((120., 10.).into()));
    let last = mouse.release(MouseButton::Main, &areas, &bindings);
    assert_eq!(last, [Msg::Knob(10., true, true)]);
    assert_eq!(mouse.release(MouseButton::Main, &areas, &bindings), []);
}

#[test]
fn drags_end_outside_of_the_window() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host, false);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((110., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((120., 10.).into()));
    let first = mouse.drag(&areas, &bindings);
    assert_eq!(first, Some(Msg::Knob(10., true, false)));
    mouse.move_to(&areas, Some((500., 10.).into()));
    mouse.move_to(&areas, None);
    let outside = mouse.drag(&areas, &bindings);
    assert_eq!(outside, Some(Msg::Knob(380., false, false)));
    let last = mouse.release(MouseButton::Main, &areas, &bindings);
    assert_eq!(last, [Msg::Knob(0., false, true)]);
}

#[test]
fn events_include_modifier_keys() {
    let mut host = TestHost::default();
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<MouseDialect, _>| {
        let area = area().on_mouse_drag(|drag| drag.modifiers);
        let area = area.on(|click: &MouseClick| click.modifiers);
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
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.modifiers = shift;
    let clicked = mouse.release(MouseButton::Main, &areas, &bindings);
    assert_eq!(clicked, [shift]);
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((20., 10.).into()));
    let dragged = mouse.drag(&areas, &bindings);
    assert_eq!(dragged, Some(shift));
    mouse.modifiers = Modifiers::default();
    let last = mouse.release(MouseButton::Main, &areas, &bindings);
    assert_eq!(last, [Modifiers::default()]);
}

#[test]
fn cancelling_ends_a_drag_without_a_click() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host, false);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((110., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    assert_eq!(mouse.cancel(&areas, &bindings), []);
    assert_eq!(mouse.release(MouseButton::Main, &areas, &bindings), []);
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((115., 10.).into()));
    assert_eq!(
        mouse.drag(&areas, &bindings),
        Some(Msg::Knob(5., true, false))
    );
    mouse.move_to(&areas, Some((117., 10.).into()));
    assert_eq!(
        mouse.cancel(&areas, &bindings),
        [Msg::Knob(2., false, true)]
    );
    assert_eq!(mouse.release(MouseButton::Main, &areas, &bindings), []);
}
