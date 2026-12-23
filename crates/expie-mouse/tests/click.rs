//! Verify which area a click belongs to.

mod common;

use std::time::Duration;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, Modifiers, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{
    MouseBinding, MouseButton, MouseDialect, MouseInput, MouseInputKind, MouseResponse,
    term_prelude::*,
};

/// Areas used in the test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    /// Area around both buttons.
    Row,
    /// Button on the left.
    Left,
    /// Button on the right.
    Right,
}

/// Areas, their handlers, and the names of pressed areas.
type Output = (Areas, Vec<MouseBinding<Name>>, Vec<Name>);

/// Build a row with two buttons that are 50 pixels wide, and an empty space.
fn build(host: &TestHost) -> Output {
    let mut pressed = Vec::new();
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<MouseDialect, Name>| {
        let pressed = std::cell::RefCell::new(&mut pressed);
        let check = |name, state: MouseState| {
            if state.pressed {
                pressed.borrow_mut().push(name);
            }
        };
        let buttons = [Name::Left, Name::Right].map(|name| {
            let button = area_with(move |state| check(name, state)).on_mouse_click(name);
            frame(50, 50).child(button)
        });
        let row = area_with(|state| {
            check(Name::Row, state);
            Array::horizontal().child(buttons)
        });
        pass.cx(&mut effects, |mut cx| {
            frame(200, 50)
                .child(row.on_mouse_click(Name::Row))
                .lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    });
    (areas, bindings, pressed)
}

/// Press the mouse at one position, and release it at another.
///
/// Returns the names of areas shown as pressed, and the clicked one.
fn drag(from: f64, to: f64) -> (Vec<Name>, Option<Name>) {
    let mut host = TestHost::default();
    let (areas, bindings, _) = build(&host);
    host.mouse.move_to(&areas, Some((from, 10.).into()));
    host.mouse.press(MouseButton::Main, &bindings);
    host.mouse.move_to(&areas, Some((to, 10.).into()));
    let (areas, bindings, pressed) = build(&host);
    let mut clicked = host.mouse.release(MouseButton::Main, &areas, &bindings);
    let (.., released) = build(&host);
    assert_eq!(released, []);
    (pressed, clicked.pop())
}

#[test]
fn clicks_belong_to_the_area_that_was_pressed_and_released() {
    use Name::{Left, Right, Row};
    assert_eq!(drag(10., 40.), (vec![Row, Left], Some(Left)));
    assert_eq!(drag(60., 60.), (vec![Row, Right], Some(Right)));
    assert_eq!(drag(10., 60.), (vec![Row, Left], Some(Row)));
    assert_eq!(drag(150., 10.), (vec![Row], Some(Row)));
    assert_eq!(drag(10., 300.), (vec![Row, Left], None));
    assert_eq!(drag(300., 10.), (vec![], None));
}

#[test]
fn input_redraws_only_when_needed() {
    use MouseInputKind::{Cancel, Leave, Move, Press, Release};
    let mut host = TestHost::default();
    let (areas, bindings, _) = build(&host);
    let mut check = |kind, effect: Option<Name>, redraw| {
        let effects = Vec::from_iter(effect);
        let modifiers = Modifiers::default();
        let time = Duration::ZERO;
        let input = MouseInput {
            kind,
            modifiers,
            time,
        };
        let response = host.mouse.handle(input, &areas, &bindings);
        assert_eq!(response, MouseResponse { effects, redraw }, "{kind:?}");
    };
    let at = |x| (x, 10.).into();
    let main = MouseButton::Main;
    check(Move(at(10.)), None, true);
    check(Move(at(20.)), None, false);
    check(Press(main, at(60.)), None, true);
    check(Move(at(61.)), None, true);
    check(Release(main, at(62.)), Some(Name::Right), true);
    check(Press(main, at(62.)), None, true);
    check(Cancel, None, true);
    check(Release(main, at(62.)), None, true);
    check(Leave, None, true);
    check(Leave, None, false);
}
