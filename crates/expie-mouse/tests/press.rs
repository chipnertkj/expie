//! Verify that each press of a button is followed by its release.

mod common;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{MouseBinding, MouseDialect, term_prelude::*};

/// Message of the test tree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The fader was pressed.
    Touch,
    /// The fader was dragged by a horizontal distance.
    Move(f64),
    /// The fader was clicked.
    Reset,
    /// The fader was released.
    LetGo,
    /// The secondary button was pressed at a horizontal position.
    Mark(f64),
    /// The secondary button was released at a horizontal position.
    Unmark(f64),
}

/// Build a fader that is 50 pixels wide, with a handle that ignores the mouse.
fn build(host: &TestHost) -> (Areas, Vec<MouseBinding<Msg>>) {
    host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
        let fader = area()
            .contents(|()| area())
            .on_mouse_press(Msg::Touch)
            .on_mouse_release(Msg::LetGo)
            .on_mouse_click(Msg::Reset)
            .on_mouse_drag(|drag| Msg::Move(drag.delta.x))
            .on_mouse_press_with(MouseButton::Secondary, |press| Msg::Mark(press.position.x))
            .on_mouse_release_with(MouseButton::Secondary, |release| {
                Msg::Unmark(release.position.x)
            });
        pass.cx(&mut effects, |mut cx| {
            frame(50, 50).child(fader).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    })
}

#[test]
fn releases_follow_clicks_and_drags() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    let main = MouseButton::Main;
    mouse.move_to(&areas, Some((10., 10.).into()));
    assert_eq!(mouse.press(main, &areas, &bindings), Some(Msg::Touch));
    let released = mouse.release(main, &areas, &bindings);
    assert_eq!(released, [Msg::Reset, Msg::LetGo]);
    assert_eq!(mouse.press(main, &areas, &bindings), Some(Msg::Touch));
    mouse.move_to(&areas, Some((100., 10.).into()));
    let released = mouse.release(main, &areas, &bindings);
    assert_eq!(released, [Msg::Move(90.), Msg::LetGo]);
    assert_eq!(mouse.press(main, &areas, &bindings), None);
    assert_eq!(mouse.release(main, &areas, &bindings), []);
}

#[test]
fn cancelling_releases_all_buttons() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    let marked = mouse.press(MouseButton::Secondary, &areas, &bindings);
    assert_eq!(marked, Some(Msg::Mark(10.)));
    assert_eq!(
        mouse.cancel(&areas, &bindings),
        [Msg::LetGo, Msg::Unmark(10.)]
    );
    assert_eq!(mouse.cancel(&areas, &bindings), []);
}

#[test]
fn buttons_ignored_during_a_drag_are_still_released() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(MouseButton::Secondary, &areas, &bindings);
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((20., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), Some(Msg::Move(10.)));
    let released = mouse.release(MouseButton::Secondary, &areas, &bindings);
    assert_eq!(released, [Msg::Unmark(20.)]);
    assert_eq!(mouse.press(MouseButton::Secondary, &areas, &bindings), None);
    assert_eq!(mouse.release(MouseButton::Secondary, &areas, &bindings), []);
    let released = mouse.release(MouseButton::Main, &areas, &bindings);
    assert_eq!(released, [Msg::Move(0.), Msg::LetGo]);
}

#[test]
fn removed_areas_are_released() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    let main = MouseButton::Main;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(main, &areas, &bindings);
    assert_eq!(mouse.release_missing(&areas, &bindings, &areas), []);
    let none = Areas::default();
    let released = mouse.release_missing(&areas, &bindings, &none);
    assert_eq!(released, [Msg::LetGo]);
    assert_eq!(mouse.release(main, &areas, &bindings), []);
    mouse.press(main, &areas, &bindings);
    mouse.move_to(&areas, Some((30., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), Some(Msg::Move(20.)));
    mouse.move_to(&areas, Some((35., 10.).into()));
    let released = mouse.release_missing(&areas, &bindings, &none);
    assert_eq!(released, [Msg::Move(5.), Msg::LetGo]);
}
