//! Safe access to the Windows functions used by this crate.
#![expect(unsafe_code, reason = "calls functions of the system")]

use std::{cell::Cell, marker::PhantomData, rc::Rc, time::Duration};

use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    UI::{
        Input::KeyboardAndMouse::{
            GetCapture, GetDoubleClickTime, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE,
            TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{GetMessageExtraInfo, GetMessageTime, WM_NCDESTROY},
    },
};

/// Message sent to a window.
#[derive(Debug, Clone, Copy)]
pub(super) struct Message {
    /// Decides the meaning of the other fields.
    pub(super) id: u32,
    /// First parameter.
    pub(super) wparam: WPARAM,
    /// Second parameter.
    pub(super) lparam: LPARAM,
    /// When the message was sent, relative to the start of the system.
    pub(super) time: Duration,
    /// Source of the message, if it was sent by a device.
    extra: LPARAM,
}

impl Message {
    /// Check if a mouse message was caused by a finger or a pen.
    pub(super) const fn is_from_touch(self) -> bool {
        /// Bits that hold the signature.
        const MASK: LPARAM = 0xFFFF_FF00;
        /// Marks messages caused by a finger or a pen.
        const SIGNATURE: LPARAM = 0xFF51_5700;
        self.extra & MASK == SIGNATURE
    }
}

/// Window that is handling a [`Message`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Window<'a> {
    /// Handle that is valid until the message is handled.
    handle: HWND,
    /// Prevents the handle from being kept for longer.
    lifetime: PhantomData<&'a HWND>,
}

impl Window<'_> {
    /// Check if a parameter of a message refers to this window.
    pub(super) fn is(self, param: LPARAM) -> bool {
        self.handle as LPARAM == param
    }

    /// Receive mouse messages even when the mouse is outside of the window.
    pub(super) fn capture(self) {
        // SAFETY: The handle is valid, and belongs to this thread.
        unsafe { SetCapture(self.handle) };
    }

    /// Check if [`Self::capture`] is in effect.
    pub(super) fn has_capture(self) -> bool {
        // SAFETY: The function has no requirements.
        unsafe { GetCapture() == self.handle }
    }

    /// Undo [`Self::capture`].
    pub(super) fn release_capture(self) {
        if self.has_capture() {
            // SAFETY: The function has no requirements.
            unsafe { ReleaseCapture() };
        }
    }

    /// Convert a position on the screen to one inside of the window.
    pub(super) fn position_from_screen(self, [x, y]: [i32; 2]) -> Option<[i32; 2]> {
        let mut point = POINT { x, y };
        // SAFETY: The struct is initialized.
        let done = unsafe { ScreenToClient(self.handle, &raw mut point) };
        (done != 0).then_some([point.x, point.y])
    }

    /// Request a single message for when the mouse leaves the window, which is
    /// sent right away if it is already outside.
    pub(super) fn track_leave(self) {
        #[expect(clippy::cast_possible_truncation, reason = "size is small")]
        let mut event = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.handle,
            dwHoverTime: 0,
        };
        // SAFETY: The struct is initialized, and its size is correct.
        unsafe { TrackMouseEvent(&raw mut event) };
    }
}

/// Check if a key was held at the time of the current message.
pub(super) fn is_key_held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: The function has no requirements.
    let state = unsafe { GetKeyState(i32::from(key)) };
    // The highest bit is set for keys that are down.
    state < 0
}

/// Get the longest time between two presses of a double click.
pub(super) fn double_click_time() -> Duration {
    // SAFETY: The function has no requirements.
    let time = unsafe { GetDoubleClickTime() };
    Duration::from_millis(time.into())
}

/// Calls a function for each message of a window until it is dropped.
///
/// The window still handles its messages as usual, after the function returns.
#[derive(Debug)]
pub(super) struct Subclass {
    /// The window, which may be destroyed before this is dropped.
    window: HWND,
    /// Shared with the window, which holds one more reference to it.
    data: Rc<Data>,
}

/// Data used by [`procedure`].
#[derive(derive_more::Debug)]
struct Data {
    /// Whether the window still refers to this data.
    attached: Cell<bool>,
    /// The function to call.
    #[debug(skip)]
    handler: Box<dyn Fn(Window<'_>, Message)>,
}

impl Subclass {
    /// Call `handler` for each message of `window`.
    ///
    /// The handler can be called again before it returns, if it uses a function
    /// that sends another message.
    ///
    /// Returns [`None`] if the window belongs to a different thread, or was not
    /// created by Windows.
    pub(super) fn new(
        window: WindowHandle<'_>,
        handler: impl Fn(Window<'_>, Message) + 'static,
    ) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = window.as_raw() else {
            return None;
        };
        let window = handle.hwnd.get() as HWND;
        let data = Rc::new(Data {
            attached: Cell::new(true),
            handler: Box::new(handler),
        });
        let shared = Rc::into_raw(Rc::clone(&data));
        // SAFETY: The handle is valid while it is borrowed. The data is kept
        // alive by its own reference for as long as it is attached.
        let attached =
            unsafe { SetWindowSubclass(window, Some(procedure), shared as usize, shared as usize) };
        if attached == 0 {
            // SAFETY: The window did not take the reference created above.
            unsafe { Rc::decrement_strong_count(shared) };
            return None;
        }
        Some(Self { window, data })
    }
}

impl Drop for Subclass {
    fn drop(&mut self) {
        if self.data.attached.get() {
            detach(self.window, &self.data);
        }
    }
}

/// Make the window stop referring to `data`, which has to be attached to it.
fn detach(window: HWND, data: &Rc<Data>) {
    let shared = Rc::as_ptr(data);
    // SAFETY: The window exists, since destroying it detaches the data. Neither
    // `Subclass` nor `Data` can leave the thread of the window.
    let detached = unsafe { RemoveWindowSubclass(window, Some(procedure), shared as usize) };
    if detached != 0 {
        data.attached.set(false);
        // SAFETY: The window no longer uses the reference it was given.
        unsafe { Rc::decrement_strong_count(shared) };
    }
}

/// Passes messages to [`Data::handler`], and then to the window.
///
/// # Safety
/// Has to be called by Windows, after being attached by [`Subclass::new`].
unsafe extern "system" fn procedure(
    window: HWND,
    id: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    shared: usize,
) -> LRESULT {
    let shared = shared as *const Data;
    // Dropping the `Subclass` inside of the handler must not free the data that
    // is being used, so this takes a reference of its own.
    // SAFETY: The window holds a reference created by `Rc::into_raw`.
    let data = unsafe {
        Rc::increment_strong_count(shared);
        Rc::from_raw(shared)
    };
    // SAFETY: The function has no requirements.
    let extra = unsafe { GetMessageExtraInfo() };
    // SAFETY: The function has no requirements.
    let time = unsafe { GetMessageTime() };
    let message = Message {
        id,
        wparam,
        lparam,
        time: Duration::from_millis(time.cast_unsigned().into()),
        extra,
    };
    let handle = Window {
        handle: window,
        lifetime: PhantomData,
    };
    (data.handler)(handle, message);
    // This is the last message of a window.
    if id == WM_NCDESTROY && data.attached.get() {
        detach(window, &data);
    }
    // SAFETY: The arguments are the ones that Windows passed to this function.
    unsafe { DefSubclassProc(window, id, wparam, lparam) }
}
