//! Verify input received from a real Wayland server, which runs as a part of
//! this test.
#![cfg(target_os = "linux")]

use std::{
    os::unix::net::UnixStream,
    ptr::NonNull,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use expie_input::Modifiers;
use expie_mouse::{
    MouseListener,
    event::{MouseButton, WheelDelta},
    input::{MouseInput, MouseInputKind},
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, WindowHandle,
};

/// The left button.
const LEFT: u32 = 0x110;

/// The right button.
const RIGHT: u32 = 0x111;

/// The last button of a mouse with 12 buttons.
const LAST: u32 = 0x11B;

/// Server side of the test.
mod server {
    use wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        backend::ClientData,
        protocol::{
            wl_compositor::{self, WlCompositor},
            wl_keyboard::{self, WlKeyboard},
            wl_pointer::{self, WlPointer},
            wl_region::{self, WlRegion},
            wl_seat::{self, Capability, WlSeat},
            wl_surface::{self, WlSurface},
        },
    };

    /// Objects created by the client.
    #[derive(Default)]
    pub struct Server {
        /// Surfaces in the order they were created.
        pub surfaces: Vec<WlSurface>,
        /// The mouse, once requested.
        pub pointer: Option<WlPointer>,
        /// The keyboard, once requested.
        pub keyboard: Option<WlKeyboard>,
        /// Number of devices that were released.
        pub released: usize,
    }

    /// Data of the only client.
    pub struct TestClient;

    impl ClientData for TestClient {}

    /// Implement [`GlobalDispatch`] with a function called for new objects.
    macro_rules! impl_global {
        ($object:ty, $init:expr) => {
            impl GlobalDispatch<$object, ()> for Server {
                fn bind(
                    _: &mut Self,
                    _: &DisplayHandle,
                    _: &Client,
                    object: New<$object>,
                    (): &(),
                    init: &mut DataInit<'_, Self>,
                ) {
                    $init(init.init(object, ()));
                }
            }
        };
    }

    /// Implement [`Dispatch`] with a function called for requests.
    macro_rules! impl_dispatch {
        ($object:ty, $request:ty, $handle:expr) => {
            impl Dispatch<$object, ()> for Server {
                fn request(
                    server: &mut Self,
                    _: &Client,
                    _: &$object,
                    request: $request,
                    (): &(),
                    _: &DisplayHandle,
                    init: &mut DataInit<'_, Self>,
                ) {
                    $handle(server, request, init);
                }
            }
        };
    }

    impl_global!(WlCompositor, drop);
    impl_global!(WlSeat, |seat: WlSeat| {
        seat.capabilities(Capability::Pointer | Capability::Keyboard);
    });

    impl_dispatch!(
        WlCompositor,
        wl_compositor::Request,
        |server: &mut Server, request, init: &mut DataInit<'_, Server>| match request {
            wl_compositor::Request::CreateSurface { id } => {
                server.surfaces.push(init.init(id, ()));
            }
            wl_compositor::Request::CreateRegion { id } => {
                init.init(id, ());
            }
            _ => {}
        }
    );
    impl_dispatch!(WlSeat, wl_seat::Request, |server: &mut Server,
                                              request,
                                              init: &mut DataInit<
        '_,
        Server,
    >| match request {
        wl_seat::Request::GetPointer { id } => {
            server.pointer = Some(init.init(id, ()));
        }
        wl_seat::Request::GetKeyboard { id } => {
            server.keyboard = Some(init.init(id, ()));
        }
        _ => {}
    });
    impl_dispatch!(
        WlPointer,
        wl_pointer::Request,
        |server: &mut Server, request, _| {
            server.released += usize::from(matches!(request, wl_pointer::Request::Release));
        }
    );
    impl_dispatch!(
        WlKeyboard,
        wl_keyboard::Request,
        |server: &mut Server, request, _| {
            server.released += usize::from(matches!(request, wl_keyboard::Request::Release));
        }
    );
    impl_dispatch!(WlSurface, wl_surface::Request, |_, _, _| {});
    impl_dispatch!(WlRegion, wl_region::Request, |_, _, _| {});

    /// Get the mouse of the client.
    pub fn pointer(server: &Server) -> &WlPointer {
        let pointer = server.pointer.as_ref().expect("pointer");
        assert!(pointer.is_alive());
        pointer
    }
}

/// Client side of the test, playing the role of a library that creates windows.
mod client {
    use wayland_client::{
        Connection, Dispatch, QueueHandle, delegate_noop,
        globals::GlobalListContents,
        protocol::{
            wl_compositor::WlCompositor,
            wl_registry::{self, WlRegistry},
            wl_surface::WlSurface,
        },
    };

    /// Ignores all events.
    pub struct Client;

    impl Dispatch<WlRegistry, GlobalListContents> for Client {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    delegate_noop!(Client: ignore WlCompositor);
    delegate_noop!(Client: ignore WlSurface);
}

/// Function to run on the thread of the server.
type Command = Box<dyn FnOnce(&mut server::Server) + Send>;

/// Run a server with a `version` of its seat until `commands` are disconnected.
fn serve(version: u32, stream: UnixStream, commands: &Receiver<Command>, done: &Sender<()>) {
    use wayland_server::{
        Display,
        protocol::{wl_compositor::WlCompositor, wl_seat::WlSeat},
    };

    let mut display = Display::<server::Server>::new().expect("display");
    let mut handle = display.handle();
    handle.create_global::<server::Server, WlCompositor, ()>(4, ());
    handle.create_global::<server::Server, WlSeat, ()>(version, ());
    let client = handle.insert_client(stream, Arc::new(server::TestClient));
    client.expect("client");
    let mut server = server::Server::default();
    loop {
        display.dispatch_clients(&mut server).expect("dispatch");
        let command = commands.recv_timeout(Duration::from_millis(1));
        match command {
            Ok(command) => {
                display.dispatch_clients(&mut server).expect("dispatch");
                command(&mut server);
                display.flush_clients().expect("flush");
                done.send(()).expect("done");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                display.flush_clients().expect("flush");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Owner of the connection.
struct TestDisplay(wayland_client::Connection);

impl HasDisplayHandle for TestDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let Self(connection) = self;
        let display = NonNull::new(connection.backend().display_ptr()).expect("display");
        let handle = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display.cast()));
        // SAFETY: The connection stays open for as long as it is borrowed.
        Ok(unsafe { DisplayHandle::borrow_raw(handle) })
    }
}

/// Window of the test, and a server that can send events to it.
struct TestWindow {
    /// Connection to the server.
    connection: wayland_client::Connection,
    /// Used to receive events.
    events: wayland_client::EventQueue<client::Client>,
    /// The first one belongs to the window.
    surfaces: [wayland_client::protocol::wl_surface::WlSurface; 2],
    /// Functions to run on the thread of the server.
    commands: Sender<Command>,
    /// Notified each time a function has run.
    done: Receiver<()>,
}

impl HasWindowHandle for TestWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        use wayland_client::Proxy as _;

        let [surface, _] = &self.surfaces;
        let surface = NonNull::new(surface.id().as_ptr()).expect("surface");
        let handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface.cast()));
        // SAFETY: The surface exists for as long as it is borrowed.
        Ok(unsafe { WindowHandle::borrow_raw(handle) })
    }
}

impl TestWindow {
    /// Start a server and create the window.
    fn new() -> Self {
        Self::with_version(9)
    }

    /// Start a server with a `version` of its seat, and create the window.
    fn with_version(version: u32) -> Self {
        use wayland_client::{
            Connection, globals::registry_queue_init, protocol::wl_compositor::WlCompositor,
        };

        let (client, server) = UnixStream::pair().expect("socket");
        let (commands, receiver) = channel();
        let (sender, done) = channel();
        std::thread::spawn(move || serve(version, server, &receiver, &sender));
        let connection = Connection::from_socket(client).expect("connection");
        let (globals, events) =
            registry_queue_init::<client::Client>(&connection).expect("registry");
        let handle = events.handle();
        let compositor = globals.bind::<WlCompositor, _, _>(&handle, 4..=4, ());
        let compositor = compositor.expect("compositor");
        let surfaces = [(); 2].map(|()| compositor.create_surface(&handle, ()));
        Self {
            connection,
            events,
            surfaces,
            commands,
            done,
        }
    }

    /// Listen to the window.
    fn listen(&self) -> MouseListener {
        let display = TestDisplay(self.connection.clone());
        MouseListener::new(self, display).expect("listener")
    }

    /// Run a function on the server, then receive the resulting events.
    fn run(&mut self, command: impl FnOnce(&mut server::Server) + Send + 'static) {
        self.events.flush().expect("flush");
        self.commands.send(Box::new(command)).expect("command");
        self.done.recv().expect("done");
        let received = self.events.roundtrip(&mut client::Client);
        received.expect("roundtrip");
    }
}

/// Take all kinds of input received by the listener.
fn kinds(listener: &MouseListener, scale: f64) -> Vec<MouseInputKind> {
    listener.inputs(scale).map(|input| input.kind).collect()
}

#[test]
fn receives_input_in_physical_pixels() {
    use MouseButton::{Main, Other, Secondary};
    use MouseInputKind::{Leave, Move, Press, Release};
    use wayland_server::protocol::wl_pointer::ButtonState::{Pressed, Released};
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[0], 10., 20.);
        pointer.button(0, 0, LEFT, Pressed);
        pointer.button(0, 0, RIGHT, Pressed);
        pointer.motion(0, -5., 300.5);
        pointer.button(0, 0, RIGHT, Released);
        pointer.button(0, 0, LEFT, Released);
        pointer.button(0, 0, LAST, Pressed);
        pointer.button(0, 0, LAST, Released);
        pointer.leave(0, &server.surfaces[0]);
    });
    let expected = [
        Move((20., 40.).into()),
        Press(Main, (20., 40.).into()),
        Press(Secondary, (20., 40.).into()),
        Move((-10., 601.).into()),
        Release(Secondary, (-10., 601.).into()),
        Release(Main, (-10., 601.).into()),
        Press(Other(12), (-10., 601.).into()),
        Release(Other(12), (-10., 601.).into()),
        Leave,
    ];
    assert_eq!(kinds(&listener, 2.), expected);
    assert_eq!(kinds(&listener, 2.), []);
}

#[test]
fn wheel_uses_steps_if_there_are_any() {
    use wayland_server::protocol::wl_pointer::Axis::{HorizontalScroll, VerticalScroll};
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[0], 1., 2.);
        pointer.frame();
        pointer.axis_value120(VerticalScroll, -30);
        pointer.axis(0, VerticalScroll, -2.5);
        pointer.frame();
        pointer.axis(0, VerticalScroll, 3.);
        pointer.axis(0, HorizontalScroll, 4.);
        pointer.frame();
    });
    let at = (2., 4.).into();
    let expected = [
        MouseInputKind::Move(at),
        MouseInputKind::Wheel(WheelDelta::Steps((0., -0.25).into()), at),
        MouseInputKind::Wheel(WheelDelta::Distance((8., 6.).into()), at),
    ];
    assert_eq!(kinds(&listener, 2.), expected);
}

#[test]
fn wheel_waits_for_a_full_step_on_older_compositors() {
    use wayland_server::protocol::wl_pointer::Axis::VerticalScroll;
    let mut window = TestWindow::with_version(5);
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[0], 1., 2.);
        for steps in [0, 1] {
            pointer.axis_discrete(VerticalScroll, steps);
            pointer.axis(0, VerticalScroll, 5.);
            pointer.frame();
        }
    });
    let at = (1., 2.).into();
    let expected = [
        MouseInputKind::Move(at),
        MouseInputKind::Wheel(WheelDelta::Steps((0., 1.).into()), at),
    ];
    assert_eq!(kinds(&listener, 1.), expected);
}

#[test]
fn input_has_the_time_of_its_event() {
    use wayland_server::protocol::wl_pointer::ButtonState::Pressed;
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[0], 1., 1.);
        pointer.motion(1200, 2., 2.);
        pointer.button(0, 1500, LEFT, Pressed);
    });
    let times = listener.inputs(1.).map(|input| input.time);
    let expected = [0, 1200, 1500].map(Duration::from_millis);
    assert_eq!(times.collect::<Vec<_>>(), expected);
}

#[test]
fn losing_the_mouse_cancels_the_press() {
    use MouseButton::Main;
    use MouseInputKind::{Cancel, Leave, Move, Press};
    use wayland_server::protocol::wl_pointer::ButtonState::{Pressed, Released};
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[0], 1., 1.);
        pointer.button(0, 0, LEFT, Pressed);
        pointer.leave(0, &server.surfaces[0]);
        pointer.enter(0, &server.surfaces[0], 2., 2.);
        pointer.button(0, 0, LEFT, Released);
    });
    let expected = [
        Move((1., 1.).into()),
        Press(Main, (1., 1.).into()),
        Cancel,
        Leave,
        Move((2., 2.).into()),
    ];
    assert_eq!(kinds(&listener, 1.), expected);
}

#[test]
fn other_windows_are_ignored() {
    use wayland_server::protocol::wl_pointer::ButtonState::Pressed;
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let pointer = server::pointer(server);
        pointer.enter(0, &server.surfaces[1], 1., 1.);
        pointer.motion(0, 2., 2.);
        pointer.button(0, 0, LEFT, Pressed);
        pointer.leave(0, &server.surfaces[1]);
    });
    assert_eq!(kinds(&listener, 1.), []);
}

#[test]
fn input_includes_modifier_keys() {
    let mut window = TestWindow::new();
    let listener = window.listen();
    window.run(|server| {
        let keyboard = server.keyboard.as_ref().expect("keyboard");
        let surface = &server.surfaces[0];
        keyboard.enter(0, surface, Vec::new());
        server::pointer(server).enter(0, surface, 0., 0.);
        for mask in [0b1, 0b100_1100, 0b10] {
            keyboard.modifiers(0, mask, 0, 0, 0);
            server::pointer(server).motion(0, 0., 0.);
        }
    });
    let none = Modifiers::default();
    let shift = Modifiers {
        shift: true,
        ..none
    };
    let others = Modifiers {
        shift: false,
        control: true,
        alt: true,
        system: true,
    };
    let inputs = listener
        .inputs(1.)
        .map(|MouseInput { modifiers, .. }| modifiers);
    // The last mask is Caps Lock.
    assert_eq!(inputs.collect::<Vec<_>>(), [none, shift, others, none]);
}

#[test]
fn window_and_listener_can_be_dropped_in_any_order() {
    let mut window = TestWindow::new();
    drop(window.listen());
    window.run(|server| assert_eq!(server.released, 2));
    let listener = window.listen();
    drop(window);
    assert_eq!(kinds(&listener, 1.), []);
}
