//! Verify that a handle reports whether its window can still be changed.

use std::thread;

use expie_app::{WindowHandle, error::WindowClosedError, window};

/// Add one to the state of a window.
fn increment(handle: &WindowHandle<i32>) -> Result<(), WindowClosedError> {
    handle.change(|state| *state += 1)
}

#[test]
fn changes_can_be_sent_until_the_window_is_dropped() {
    let window = window(|| 0);
    let handle = window.handle();
    let other = handle.clone();
    let result = thread::spawn(move || increment(&other)).join();
    assert_eq!(result.expect("thread"), Ok(()));
    drop(window);
    assert_eq!(increment(&handle), Err(WindowClosedError));
}
