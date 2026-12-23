//! Mouse input from window messages.

use std::{cell::Cell, time::Duration};

use expie_input::Modifiers;
use expie_paint::kurbo::{Point, Vec2};
use raw_window_handle::WindowHandle;
use windows_sys::Win32::{
    System::SystemServices::{MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MK_XBUTTON1, MK_XBUTTON2},
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT},
        WindowsAndMessaging::{
            WHEEL_DELTA, WM_CAPTURECHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MBUTTONDBLCLK, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
            WM_MOUSEWHEEL, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDBLCLK,
            WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1, XBUTTON2,
        },
    },
};

use self::sys::{Message, Subclass, Window};
use crate::{
    error::ListenError,
    event::{MouseButton, WheelDelta},
    input::{MouseInput, MouseInputKind},
    listener::Queue,
};

mod sys;

/// Fills a [`Queue`] using messages of a window until it is dropped.
#[derive(Debug)]
pub(crate) struct Listener {
    /// Receives the messages.
    _subclass: Subclass,
}

/// Get the longest time between two presses of a double click.
pub(crate) fn double_click_time() -> Duration {
    sys::double_click_time()
}

impl Listener {
    /// Start listening to `window`.
    pub(crate) fn new(window: WindowHandle<'_>, queue: Queue) -> Result<Self, ListenError> {
        let state = State::default();
        let handler = move |window: Window<'_>, message| {
            if let Some(kind) = state.handle(window, message) {
                queue.push(MouseInput {
                    kind,
                    modifiers: modifiers(),
                    time: message.time,
                });
            }
        };
        let subclass = Subclass::new(window, handler).ok_or(ListenError::Refused)?;
        Ok(Self {
            _subclass: subclass,
        })
    }
}

/// What is known about the mouse from previous messages.
///
/// Uses [`Cell`]s because capturing the mouse sends another message before it
/// returns.
#[derive(Debug, Default)]
struct State {
    /// Whether the window will be told when the mouse leaves.
    tracked: Cell<bool>,
    /// Whether a button was pressed in the window and is still held.
    pressed: Cell<bool>,
}

impl State {
    /// Turn a message into input, unless it is about something else.
    fn handle(&self, window: Window<'_>, message: Message) -> Option<MouseInputKind> {
        match message.id {
            WM_CAPTURECHANGED if !window.is(message.lparam) => {
                let pressed = self.pressed.replace(false);
                return pressed.then_some(MouseInputKind::Cancel);
            }
            WM_MOUSELEAVE => {
                self.tracked.set(false);
                return (!window.has_capture()).then_some(MouseInputKind::Leave);
            }
            _ => {}
        }
        // Windows also sends these messages for fingers and pens.
        if message.is_from_touch() {
            return None;
        }
        let position = position(message.lparam);
        match message.id {
            WM_MOUSEMOVE => {
                // Tracking would stop right away if the mouse is outside, so it
                // has to wait until the mouse is released.
                if !window.has_capture() && !self.tracked.replace(true) {
                    window.track_leave();
                }
                Some(MouseInputKind::Move(position))
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => {
                // The release has to be received even outside of the window.
                window.capture();
                self.pressed.set(true);
                Some(MouseInputKind::Press(button(message)?, position))
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let [_, amount] = halves(message.wparam.cast_signed());
                let steps = f64::from(amount) / f64::from(WHEEL_DELTA);
                let steps = if message.id == WM_MOUSEWHEEL {
                    Vec2::new(0., -steps)
                } else {
                    Vec2::new(steps, 0.)
                };
                // Unlike in other messages, the position is relative to the
                // screen.
                let [x, y] = window.position_from_screen(halves(message.lparam).map(i32::from))?;
                let position = Point::new(x.into(), y.into());
                Some(MouseInputKind::Wheel(WheelDelta::Steps(steps), position))
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => {
                let pressed = self.pressed.get();
                self.release_capture(window, message);
                let button = button(message)?;
                pressed.then_some(MouseInputKind::Release(button, position))
            }
            _ => None,
        }
    }

    /// Stop capturing the mouse once all buttons are released.
    fn release_capture(&self, window: Window<'_>, message: Message) {
        const BUTTONS: u32 = MK_LBUTTON | MK_MBUTTON | MK_RBUTTON | MK_XBUTTON1 | MK_XBUTTON2;
        if message.wparam & BUTTONS as usize == 0 {
            self.pressed.set(false);
            window.release_capture();
            // The mouse may already be outside, in which case this sends the
            // message that was ignored during the capture.
            self.tracked.set(true);
            window.track_leave();
        }
    }
}

/// Get the button that a message is about.
const fn button(message: Message) -> Option<MouseButton> {
    match message.id {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => Some(MouseButton::Main),
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_RBUTTONUP => Some(MouseButton::Secondary),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_MBUTTONUP => Some(MouseButton::Middle),
        WM_XBUTTONDOWN | WM_XBUTTONDBLCLK | WM_XBUTTONUP =>
        {
            #[expect(clippy::cast_possible_truncation, reason = "each half is a u16")]
            match (message.wparam >> 16) as u16 {
                XBUTTON1 => Some(MouseButton::Back),
                XBUTTON2 => Some(MouseButton::Forward),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Get the position stored in a mouse message.
fn position(lparam: isize) -> Point {
    let [x, y] = halves(lparam).map(f64::from);
    Point { x, y }
}

/// Get the low and the high half of a parameter.
fn halves(param: isize) -> [i16; 2] {
    #[expect(clippy::cast_possible_truncation, reason = "each half is an i16")]
    [param, param >> 16].map(|half| half as i16)
}

/// Get the modifier keys held at the time of the current message.
fn modifiers() -> Modifiers {
    Modifiers {
        shift: sys::is_key_held(VK_SHIFT),
        control: sys::is_key_held(VK_CONTROL),
        alt: sys::is_key_held(VK_MENU),
        system: sys::is_key_held(VK_LWIN) || sys::is_key_held(VK_RWIN),
    }
}
