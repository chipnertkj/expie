//! Verify which area a click belongs to.

mod common;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, InputBinding, InputDialect, term_prelude::*};
use expie_layout::term_prelude::*;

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
type Output = (Areas, Vec<InputBinding<Name>>, Vec<Name>);

/// Build a row with two buttons that are 50 pixels wide, and an empty space.
fn build(host: &TestHost) -> Output {
    let mut pressed = Vec::new();
    let (areas, bindings) = host.scope(|mut pass, mut effects: Effects<InputDialect, Name>| {
        let pressed = std::cell::RefCell::new(&mut pressed);
        let check = |name, state: AreaState| {
            if state.pressed {
                pressed.borrow_mut().push(name);
            }
        };
        let buttons = [Name::Left, Name::Right].map(|name| {
            let button = area(move |state| check(name, state)).on_click(name);
            frame(50, 50).child(button)
        });
        let row = area(|state| {
            check(Name::Row, state);
            Array::horizontal().child(buttons)
        });
        pass.cx(&mut effects, |mut cx| {
            frame(200, 50).child(row.on_click(Name::Row)).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    });
    (areas, bindings, pressed)
}

/// Press the pointer at one position, and release it at another.
///
/// Returns the names of areas shown as pressed, and the clicked one.
fn drag(from: f64, to: f64) -> (Vec<Name>, Option<Name>) {
    let mut host = TestHost::default();
    let (areas, ..) = build(&host);
    host.input.move_pointer(&areas, Some((from, 10.).into()));
    host.input.press_pointer();
    host.input.move_pointer(&areas, Some((to, 10.).into()));
    let (areas, bindings, pressed) = build(&host);
    let click = host.input.release_pointer();
    let (.., released) = build(&host);
    assert_eq!(released, []);
    let clicked = click.and_then(|(area, click)| areas.send(&bindings, area, &click));
    (pressed, clicked)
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
