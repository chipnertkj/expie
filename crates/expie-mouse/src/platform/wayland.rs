//! Mouse input from a Wayland compositor.

use std::cell::RefCell;

use expie_input::Modifiers;
use expie_paint::kurbo::Point;
use raw_window_handle::HasDisplayHandle;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::{
        wl_keyboard::{self, WlKeyboard},
        wl_pointer::{self, ButtonState, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, Capability, WlSeat},
    },
};

use self::sys::SharedConnection;
use crate::{MouseButton, MouseInput, MouseInputKind, error::ListenError, listener::Queue};

mod sys;

/// Fills a [`Queue`] with events of the compositor when polled.
pub(crate) struct Listener {
    /// Connection of the app, and what is known from its previous events.
    inner: RefCell<(SharedConnection<State>, State)>,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener").finish_non_exhaustive()
    }
}

impl Listener {
    /// Start listening to the window with the given address of its `surface`.
    pub(crate) fn new(
        surface: usize,
        display: impl HasDisplayHandle + 'static,
        queue: Queue,
    ) -> Result<Self, ListenError> {
        let mut connection = SharedConnection::new(display).ok_or(ListenError::Unsupported)?;
        let mut state = State {
            surface,
            queue,
            seats: Vec::new(),
            modifiers: Modifiers::default(),
            scale: 1.,
            focus: None,
        };
        connection.init(|connection, events| {
            connection.display().get_registry(events, ());
        });
        // The first response has the seats, the second one their devices, and
        // the third one is needed if the mouse is already over the window.
        for _ in 0..3 {
            let done = connection.roundtrip(&mut state);
            done.ok_or(ListenError::Refused)?;
        }
        let inner = RefCell::new((connection, state));
        Ok(Self { inner })
    }

    /// Handle events that were received so far.
    pub(crate) fn poll(&self, scale: f64) {
        let (connection, state) = &mut *self.inner.borrow_mut();
        state.scale = scale;
        connection.dispatch(state);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let (connection, state) = self.inner.get_mut();
        for seat in state.seats.drain(..) {
            seat.release();
        }
        connection.flush();
    }
}

/// What is known from previous events.
struct State {
    /// Address of the surface to listen to.
    surface: usize,
    /// Input to be handled by the app.
    queue: Queue,
    /// All seats of the user, who usually has only one.
    seats: Vec<Seat>,
    /// Modifier keys that are held.
    modifiers: Modifiers,
    /// Number of physical pixels for each unit of a position.
    scale: f64,
    /// The mouse that is over the surface.
    focus: Option<Focus>,
}

/// Group of input devices.
struct Seat {
    /// Identifies the seat in the registry.
    name: u32,
    /// Used to get the devices.
    proxy: WlSeat,
    /// The mouse, if there is one.
    pointer: Option<WlPointer>,
    /// The keyboard, if there is one.
    keyboard: Option<WlKeyboard>,
}

impl Seat {
    /// Tell the compositor to stop sending events.
    fn release(self) {
        let Self {
            name: _,
            proxy,
            pointer,
            keyboard,
        } = self;
        if let Some(pointer) = pointer {
            pointer.release();
        }
        if let Some(keyboard) = keyboard {
            keyboard.release();
        }
        proxy.release();
    }
}

/// Mouse that is over the surface.
struct Focus {
    /// The source of events. Other mice are ignored.
    pointer: WlPointer,
    /// The last known position.
    position: Point,
    /// Buttons that were pressed on the surface and are still held.
    pressed: Vec<MouseButton>,
}

/// Version of a seat to use. The first one that allows releasing it.
const SEAT_VERSION: u32 = 5;

/// Get a button from its code, or [`None`] if it does not belong to a mouse.
///
/// Linux uses 16 codes starting with `BTN_MOUSE` for the buttons of a mouse, in
/// the order of their numbers.
fn button(code: u32) -> Option<MouseButton> {
    /// Code of the first button, from `linux/input-event-codes.h`.
    const BTN_MOUSE: u32 = 0x110;
    Some(match code.checked_sub(BTN_MOUSE)? {
        0 => MouseButton::Main,
        1 => MouseButton::Secondary,
        2 => MouseButton::Middle,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        index @ 5..16 => MouseButton::Other(u16::try_from(index + 1).ok()?),
        _ => return None,
    })
}

impl State {
    /// Add input to the queue.
    fn push(&self, kind: MouseInputKind) {
        let modifiers = self.modifiers;
        self.queue.push(MouseInput { kind, modifiers });
    }

    /// Get the focus, if it belongs to `pointer`.
    fn focus_of(&mut self, pointer: &WlPointer) -> Option<&mut Focus> {
        let focus = self.focus.as_mut();
        focus.filter(|focus| focus.pointer == *pointer)
    }

    /// Convert a position to physical pixels.
    fn position(&self, x: f64, y: f64) -> Point {
        Point::new(x * self.scale, y * self.scale)
    }

    /// Handle a mouse leaving the surface or being disconnected.
    fn leave(&mut self, pointer: &WlPointer) {
        let Some(Focus { pressed, .. }) = self.focus_of(pointer) else {
            return;
        };
        // The mouse stays with the surface while a button is held, so this
        // means that the compositor took it away.
        if !pressed.is_empty() {
            self.push(MouseInputKind::Cancel);
        }
        self.push(MouseInputKind::Leave);
        self.focus = None;
    }

    /// Handle an event of a mouse.
    fn pointer_event(&mut self, pointer: &WlPointer, event: &wl_pointer::Event) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } if surface.id().as_ptr() as usize == self.surface => {
                let position = self.position(*surface_x, *surface_y);
                self.focus = Some(Focus {
                    pointer: pointer.clone(),
                    position,
                    pressed: Vec::new(),
                });
                self.push(MouseInputKind::Move(position));
            }
            wl_pointer::Event::Leave { .. } => self.leave(pointer),
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let position = self.position(*surface_x, *surface_y);
                if let Some(focus) = self.focus_of(pointer) {
                    focus.position = position;
                    self.push(MouseInputKind::Move(position));
                }
            }
            wl_pointer::Event::Button {
                button: code,
                state,
                ..
            } => {
                let Some(button) = button(*code) else {
                    return;
                };
                let Some(focus) = self.focus_of(pointer) else {
                    return;
                };
                let position = focus.position;
                let held = focus.pressed.iter().position(|held| *held == button);
                match (state, held) {
                    (WEnum::Value(ButtonState::Pressed), None) => {
                        focus.pressed.push(button);
                        self.push(MouseInputKind::Press(button, position));
                    }
                    (WEnum::Value(ButtonState::Released), Some(index)) => {
                        focus.pressed.swap_remove(index);
                        self.push(MouseInputKind::Release(button, position));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _connection: &Connection,
        events: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == WlSeat::interface().name && version >= SEAT_VERSION => {
                state.seats.push(Seat {
                    name,
                    proxy: registry.bind(name, SEAT_VERSION, events, ()),
                    pointer: None,
                    keyboard: None,
                });
            }
            wl_registry::Event::GlobalRemove { name } => {
                let removed = state.seats.extract_if(.., |seat| seat.name == name);
                for seat in removed.collect::<Vec<_>>() {
                    if let Some(pointer) = &seat.pointer {
                        state.leave(pointer);
                    }
                    seat.release();
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _connection: &Connection,
        events: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        let Some(found) = state.seats.iter_mut().find(|found| found.proxy == *seat) else {
            return;
        };
        if !capabilities.contains(Capability::Keyboard) {
            if let Some(keyboard) = found.keyboard.take() {
                keyboard.release();
                state.modifiers = Modifiers::default();
            }
        } else if found.keyboard.is_none() {
            found.keyboard = Some(seat.get_keyboard(events, ()));
        }
        if !capabilities.contains(Capability::Pointer) {
            if let Some(pointer) = found.pointer.take() {
                state.leave(&pointer);
                pointer.release();
            }
        } else if found.pointer.is_none() {
            found.pointer = Some(seat.get_pointer(events, ()));
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        pointer: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _connection: &Connection,
        _events: &QueueHandle<Self>,
    ) {
        state.pointer_event(pointer, &event);
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _keyboard: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _connection: &Connection,
        _events: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                ..
            } => state.modifiers = modifiers(mods_depressed | mods_latched),
            wl_keyboard::Event::Leave { .. } => state.modifiers = Modifiers::default(),
            _ => {}
        }
    }
}

/// Get modifier keys from a mask, where each bit is a modifier defined by X11.
const fn modifiers(mask: u32) -> Modifiers {
    Modifiers {
        shift: mask & 1 != 0,
        control: mask & (1 << 2) != 0,
        alt: mask & (1 << 3) != 0,
        system: mask & (1 << 6) != 0,
    }
}
