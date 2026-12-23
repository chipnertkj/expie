//! Verify input received from a real window on Windows.
#![cfg(windows)]

use std::{num::NonZeroIsize, ptr::null_mut};

use expie_mouse::{
    MouseListener,
    error::ListenError,
    event::{MouseButton, WheelDelta},
    input::MouseInputKind,
};
use raw_window_handle::{DisplayHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        UI::{
            Controls::WM_MOUSELEAVE,
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, SendMessageW, SetMessageExtraInfo, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN,
                WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP, WS_POPUP,
            },
        },
    },
    w,
};

/// The left button, as described by mouse messages.
const LEFT: usize = 1;

/// The right button, as described by mouse messages.
const RIGHT: usize = 2;

/// Hidden window of this test.
struct TestWindow(HWND);

impl TestWindow {
    /// Create the window at `(50, 70)` on the screen.
    fn new() -> Self {
        let (class, name) = (w!("STATIC"), w!("test"));
        // SAFETY: Both strings end with a null, and the class always exists.
        let handle = unsafe {
            let (parent, menu, instance) = (null_mut(), null_mut(), null_mut());
            CreateWindowExW(
                0,
                class,
                name,
                WS_POPUP,
                50,
                70,
                100,
                100,
                parent,
                menu,
                instance,
                null_mut(),
            )
        };
        assert!(!handle.is_null());
        Self(handle)
    }

    /// Get a handle used to listen to the window.
    fn handle(&self) -> WindowHandle<'_> {
        let Self(handle) = self;
        let handle = NonZeroIsize::new(*handle as isize).expect("handle");
        let handle = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        // SAFETY: The window exists for as long as it is borrowed.
        unsafe { WindowHandle::borrow_raw(handle) }
    }

    /// Send a mouse message, with the buttons held after it.
    fn send(&self, id: u32, buttons: usize, [x, y]: [i16; 2]) {
        let Self(handle) = self;
        let [x, y] = [x, y].map(|v| u32::from(v.cast_unsigned()));
        let position = (y << 16 | x).cast_signed() as isize;
        // SAFETY: The window belongs to this thread.
        unsafe { SendMessageW(*handle, id, buttons, position) };
    }

    /// Check if the window has captured the mouse.
    fn has_capture(&self) -> bool {
        let Self(handle) = self;
        // SAFETY: The function has no requirements.
        unsafe { GetCapture() == *handle }
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        let Self(handle) = self;
        // SAFETY: The window belongs to this thread.
        unsafe { DestroyWindow(*handle) };
    }
}

/// Take all kinds of input received by the listener.
fn kinds(listener: &MouseListener) -> Vec<MouseInputKind> {
    listener.inputs(1.).map(|input| input.kind).collect()
}

#[test]
fn receives_input_even_outside_of_the_window() {
    use MouseButton::Main;
    use MouseInputKind::{Leave, Move, Press, Release};
    let window = TestWindow::new();
    let listener =
        MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    window.send(WM_MOUSEMOVE, 0, [10, 20]);
    window.send(WM_LBUTTONDOWN, LEFT, [11, 20]);
    assert!(window.has_capture());
    window.send(WM_MOUSELEAVE, 0, [0, 0]);
    window.send(WM_MOUSEMOVE, LEFT, [-5, 300]);
    window.send(WM_LBUTTONUP, 0, [-6, 300]);
    assert!(!window.has_capture());
    window.send(WM_MOUSELEAVE, 0, [0, 0]);
    let expected = [
        Move((10., 20.).into()),
        Press(Main, (11., 20.).into()),
        Move((-5., 300.).into()),
        Release(Main, (-6., 300.).into()),
        Leave,
    ];
    assert_eq!(kinds(&listener), expected);
    assert_eq!(kinds(&listener), []);
}

#[test]
fn losing_the_mouse_cancels_the_press() {
    use MouseButton::Main;
    use MouseInputKind::{Cancel, Press};
    let window = TestWindow::new();
    let listener =
        MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    window.send(WM_LBUTTONDOWN, LEFT, [1, 1]);
    // SAFETY: The function has no requirements.
    unsafe { ReleaseCapture() };
    window.send(WM_LBUTTONUP, 0, [1, 1]);
    assert_eq!(kinds(&listener), [Press(Main, (1., 1.).into()), Cancel]);
}

#[test]
fn mouse_is_captured_until_all_buttons_are_released() {
    use MouseButton::{Back, Forward, Main, Secondary};
    use MouseInputKind::{Press, Release};
    let window = TestWindow::new();
    let listener =
        MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    window.send(WM_LBUTTONDOWN, LEFT, [1, 1]);
    window.send(WM_RBUTTONDOWN, LEFT | RIGHT, [1, 1]);
    window.send(WM_LBUTTONUP, RIGHT, [1, 1]);
    assert!(window.has_capture());
    window.send(WM_RBUTTONUP, 0, [1, 1]);
    assert!(!window.has_capture());
    window.send(WM_XBUTTONDOWN, 1 << 16, [1, 1]);
    window.send(WM_XBUTTONUP, 1 << 16, [1, 1]);
    window.send(WM_XBUTTONDOWN, 2 << 16, [1, 1]);
    window.send(WM_XBUTTONUP, 2 << 16, [1, 1]);
    assert!(!window.has_capture());
    let at = (1., 1.).into();
    let expected = [
        Press(Main, at),
        Press(Secondary, at),
        Release(Main, at),
        Release(Secondary, at),
        Press(Back, at),
        Release(Back, at),
        Press(Forward, at),
        Release(Forward, at),
    ];
    assert_eq!(kinds(&listener), expected);
}

#[test]
fn wheel_is_measured_in_steps() {
    let window = TestWindow::new();
    let listener =
        MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    let wheel = |amount: i16| usize::from(amount.cast_unsigned()) << 16;
    window.send(WM_MOUSEWHEEL, wheel(120), [51, 72]);
    window.send(WM_MOUSEWHEEL, wheel(-30), [51, 72]);
    window.send(WM_MOUSEHWHEEL, wheel(240), [51, 72]);
    let steps = [(0., -1.), (0., 0.25), (2., 0.)];
    let expected =
        steps.map(|steps| MouseInputKind::Wheel(WheelDelta::Steps(steps.into()), (1., 2.).into()));
    assert_eq!(kinds(&listener), expected);
}

#[test]
fn fingers_and_pens_are_left_out() {
    let window = TestWindow::new();
    let listener =
        MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    // SAFETY: The function has no requirements.
    let previous = unsafe { SetMessageExtraInfo(0xFF51_5780) };
    window.send(WM_LBUTTONDOWN, LEFT, [1, 1]);
    window.send(WM_LBUTTONUP, 0, [1, 1]);
    // SAFETY: The function has no requirements.
    unsafe { SetMessageExtraInfo(previous) };
    assert_eq!(kinds(&listener), []);
}

#[test]
fn window_and_listeners_can_be_dropped_in_any_order() {
    let window = TestWindow::new();
    let first = MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    let second = MouseListener::new(&window.handle(), DisplayHandle::windows()).expect("listener");
    drop(first);
    window.send(WM_MOUSEMOVE, 0, [1, 1]);
    assert_eq!(kinds(&second).len(), 1);
    drop(window);
    assert_eq!(kinds(&second), []);
    drop(second);
}

#[test]
fn windows_of_other_threads_are_refused() {
    let window = TestWindow::new();
    let TestWindow(handle) = &window;
    let handle = NonZeroIsize::new(*handle as isize).expect("handle");
    let refused = std::thread::spawn(move || {
        let handle = RawWindowHandle::Win32(Win32WindowHandle::new(handle));
        // SAFETY: The window exists until this thread is joined.
        let handle = unsafe { WindowHandle::borrow_raw(handle) };
        matches!(
            MouseListener::new(&handle, DisplayHandle::windows()),
            Err(ListenError::Refused)
        )
    });
    assert!(refused.join().expect("thread"));
}
