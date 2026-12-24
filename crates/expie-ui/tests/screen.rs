//! Verify that a screen turns input into messages, and passes the messages to
//! the user interface.

use std::time::Duration;

use expie_input::{Modifiers, term_prelude::*};
use expie_layout::term_prelude::*;
use expie_mouse::{
    input::{MouseInput, MouseInputKind},
    term_prelude::*,
};
use expie_paint::kurbo::Size;
use expie_ui::{Screen, Ui, View, WindowInfo, error::BuildError};

/// Message of a [`Strip`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Msg {
    /// The fader was pressed.
    Touch,
    /// The fader was dragged by a vertical distance.
    Move(f64),
    /// The fader was released.
    LetGo,
}

/// State of the test, which records all messages.
struct Strip {
    /// Messages received so far.
    messages: Vec<Msg>,
    /// Whether to show the fader.
    has_fader: bool,
    /// Whether to ask for a layout with no solution.
    is_broken: bool,
}

impl Ui for Strip {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) {
        self.messages.push(msg);
    }

    fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, Msg> {
        let fader = area()
            .on_mouse_press(Msg::Touch)
            .on_mouse_drag(|drag| Msg::Move(drag.delta.y))
            .on_mouse_release(Msg::LetGo);
        let fader = self.has_fader.then(|| frame(20, 100).child(fader));
        let broken = Array::horizontal().child(align().child(()));
        (fader, self.is_broken.then_some(broken))
    }
}

/// Window used by all tests, with two pixels for each scene unit.
const WINDOW: WindowInfo = WindowInfo {
    size: Size::new(100., 100.),
    scale: 2.,
};

/// Create a state with a fader, and a screen that shows it.
fn open() -> (Strip, Screen<Strip>) {
    let mut strip = Strip {
        messages: Vec::new(),
        has_fader: true,
        is_broken: false,
    };
    let mut screen = Screen::default();
    screen.build(&mut strip, WINDOW).expect("build");
    (strip, screen)
}

/// Pass input to a screen.
fn send(strip: &mut Strip, screen: &mut Screen<Strip>, kind: MouseInputKind) -> bool {
    let input = MouseInput {
        kind,
        modifiers: Modifiers::default(),
        time: Duration::ZERO,
    };
    screen.input(strip, input)
}

#[test]
fn movement_between_frames_is_a_single_message() {
    let (mut strip, mut screen) = open();
    let press = MouseInputKind::Press(MouseButton::Main, (10., 10.).into());
    assert!(send(&mut strip, &mut screen, press));
    for y in [30., 50., 70.] {
        send(
            &mut strip,
            &mut screen,
            MouseInputKind::Move((10., y).into()),
        );
    }
    assert_eq!(strip.messages, [Msg::Touch]);
    screen.build(&mut strip, WINDOW).expect("build");
    assert_eq!(strip.messages, [Msg::Touch, Msg::Move(30.)]);
}

#[test]
fn removed_controls_are_released() {
    let (mut strip, mut screen) = open();
    let press = MouseInputKind::Press(MouseButton::Main, (10., 10.).into());
    send(&mut strip, &mut screen, press);
    strip.has_fader = false;
    screen.build(&mut strip, WINDOW).expect("build");
    assert_eq!(strip.messages, [Msg::Touch, Msg::LetGo]);
    let release = MouseInputKind::Release(MouseButton::Main, (10., 10.).into());
    send(&mut strip, &mut screen, release);
    assert_eq!(strip.messages, [Msg::Touch, Msg::LetGo]);
}

#[test]
fn input_uses_the_last_view_that_was_built() {
    let (mut strip, mut screen) = open();
    (strip.is_broken, strip.has_fader) = (true, false);
    let result = screen.build(&mut strip, WINDOW);
    assert!(matches!(result, Err(BuildError::Layout(_))));
    let press = MouseInputKind::Press(MouseButton::Main, (10., 10.).into());
    send(&mut strip, &mut screen, press);
    assert_eq!(strip.messages, [Msg::Touch]);
}
