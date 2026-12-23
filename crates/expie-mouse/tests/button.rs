//! Verify that each button of the mouse has its own handlers.

mod common;

use common::TestHost;
use expie_elab::{Effects, trait_prelude::*};
use expie_input::{Areas, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{MouseBinding, MouseDialect, term_prelude::*};
use expie_paint::kurbo::Rect;

/// Message of the test tree.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The clip was clicked.
    Select,
    /// The clip was dragged by a horizontal distance.
    MoveClip(f64),
    /// The menu of the timeline was opened at a horizontal position.
    Menu(f64),
    /// The timeline was dragged by a horizontal distance.
    Pan(f64),
    /// The sixth button was clicked.
    Split,
}

/// Build a timeline that is 100 pixels wide, with a clip on its left half.
fn build(host: &TestHost) -> (Areas, Vec<MouseBinding<Msg>>) {
    host.scope(|mut pass, mut effects: Effects<MouseDialect, Msg>| {
        let clip = area()
            .on_mouse_click(Msg::Select)
            .on_mouse_click_with(MouseButton::Other(6), |_| Msg::Split)
            .on_mouse_drag(|drag| {
                assert_eq!(drag.area, Rect::new(0., 0., 50., 50.));
                Msg::MoveClip(drag.delta.x)
            });
        let clip = Array::horizontal().child(frame(50, 50).child(clip));
        let timeline = area()
            .contents(|()| clip)
            .on_mouse_click_with(MouseButton::Secondary, |click| {
                assert_eq!(click.area, Rect::new(0., 0., 100., 50.));
                Msg::Menu(click.position.x)
            })
            .on_mouse_drag_with(MouseButton::Middle, |drag| Msg::Pan(drag.delta.x));
        pass.cx(&mut effects, |mut cx| {
            frame(100, 50).child(timeline).lower(&mut cx);
        });
        let (areas, effects) = pass.finalize(effects);
        (areas, effects.into_vec())
    })
}

#[test]
fn clicks_are_handled_by_the_nearest_area_that_uses_the_button() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    let mut click = |button| {
        mouse.press(button, &areas, &bindings);
        mouse.release(button, &areas, &bindings)
    };
    assert_eq!(click(MouseButton::Main), [Msg::Select]);
    assert_eq!(click(MouseButton::Secondary), [Msg::Menu(10.)]);
    assert_eq!(click(MouseButton::Other(6)), [Msg::Split]);
    assert_eq!(click(MouseButton::Other(7)), []);
}

#[test]
fn buttons_can_be_clicked_while_another_one_is_held() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.press(MouseButton::Secondary, &areas, &bindings);
    let first = mouse.release(MouseButton::Main, &areas, &bindings);
    let second = mouse.release(MouseButton::Secondary, &areas, &bindings);
    assert_eq!(first, [Msg::Select]);
    assert_eq!(second, [Msg::Menu(10.)]);
}

#[test]
fn other_buttons_do_nothing_during_a_drag() {
    let mut host = TestHost::default();
    let (areas, bindings) = build(&host);
    let mouse = &mut host.mouse;
    mouse.move_to(&areas, Some((10., 10.).into()));
    mouse.press(MouseButton::Secondary, &areas, &bindings);
    mouse.press(MouseButton::Middle, &areas, &bindings);
    mouse.move_to(&areas, Some((20., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), Some(Msg::Pan(10.)));
    mouse.press(MouseButton::Main, &areas, &bindings);
    mouse.move_to(&areas, Some((25., 10.).into()));
    assert_eq!(mouse.drag(&areas, &bindings), Some(Msg::Pan(5.)));
    for button in [MouseButton::Secondary, MouseButton::Main] {
        assert_eq!(mouse.release(button, &areas, &bindings), []);
    }
    let last = mouse.release(MouseButton::Middle, &areas, &bindings);
    assert_eq!(last, [Msg::Pan(0.)]);
}
