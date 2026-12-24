//! Event loop that runs a window.

use std::sync::{
    Arc,
    mpsc::{self, Receiver},
};

use expie_mouse::{MouseListener, input::MouseInput};
use expie_paint::kurbo::Size;
use expie_ui::{Kit, Screen, Ui, WindowInfo};
use expie_window::{
    Renderer, Surface,
    winit::{
        application::ApplicationHandler,
        dpi::LogicalSize,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
        window::{Window, WindowId},
    },
};

use crate::{AppWindow, WindowHandle, error::RunError, handle::SentChangeFn};

/// Open a window, and wait until it is closed.
pub(crate) fn run<U: Ui<K>, K: Kit + Default>(mut window: AppWindow<'_, U>) -> Result<(), RunError>
where
    K::Input: From<MouseInput>,
{
    let event_loop = EventLoop::new()?;
    let renderer = Renderer::new()?;
    let (sender, changes) = mpsc::channel();
    let proxy = event_loop.create_proxy();
    let ui = (window.open)(WindowHandle {
        sender,
        proxy: proxy.clone(),
    });
    let mut runtime = Runtime {
        window,
        ui,
        changes,
        screen: Screen::default(),
        proxy,
        renderer,
        opened: None,
        result: Ok(()),
    };
    event_loop.run_app(&mut runtime)?;
    runtime.result
}

/// The window, once it was opened by the system.
struct Opened {
    /// Contents of the window.
    surface: Surface,
    /// Receives input from the mouse.
    mouse: MouseListener,
}

/// Runs a window until it is closed.
struct Runtime<'a, U: Ui<K>, K: Kit> {
    /// Description of the window.
    window: AppWindow<'a, U>,
    /// The user interface shown by the window.
    ui: U,
    /// Receives changes from other threads.
    changes: Receiver<SentChangeFn<U>>,
    /// Builds the view and handles input.
    screen: Screen<U, K>,
    /// Wakes the event loop.
    proxy: EventLoopProxy<()>,
    /// Graphics state.
    renderer: Renderer,
    /// The window, if it is open.
    opened: Option<Opened>,
    /// Returned by [`AppWindow::run`] once the window is closed.
    result: Result<(), RunError>,
}

impl<U: Ui<K>, K: Kit> Runtime<'_, U, K>
where
    K::Input: From<MouseInput>,
{
    /// Open the window.
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Opened, RunError> {
        let mut attributes = Window::default_attributes().with_title(&self.window.title);
        if let Some(Size { width, height }) = self.window.size {
            attributes = attributes.with_inner_size(LogicalSize { width, height });
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let mouse = MouseListener::new(&window, event_loop.owned_display_handle())?;
        let surface = self.renderer.create_surface(window)?;
        Ok(Opened { surface, mouse })
    }

    /// Build the view and show it.
    fn draw(&mut self) -> Result<(), RunError> {
        let Some(Opened { surface, .. }) = &mut self.opened else {
            return Ok(());
        };
        let window = surface.window();
        let (size, scale) = (window.inner_size(), window.scale_factor());
        // Minimized windows have no size.
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let info = WindowInfo {
            size: Size::new(size.width.into(), size.height.into()) / scale,
            scale,
        };
        let scene = self.screen.build(&mut self.ui, info)?;
        let background = self.window.background;
        self.renderer.present(surface, scene, background)?;
        Ok(())
    }

    /// Handle all input received since the last call of this method.
    fn handle_input(&mut self) {
        let Some(Opened { surface, mouse }) = &self.opened else {
            return;
        };
        let window = surface.window();
        for input in mouse.inputs(window.scale_factor()) {
            if self.screen.input(&mut self.ui, input.into()) {
                window.request_redraw();
            }
        }
    }

    /// Make all changes sent by other threads.
    fn make_changes(&mut self) {
        let mut changed = false;
        for change in self.changes.try_iter() {
            change(&mut self.ui);
            changed = true;
        }
        if changed && let Some(Opened { surface, .. }) = &self.opened {
            surface.window().request_redraw();
        }
    }

    /// Handle a click on the close button of the window.
    fn request_close(&mut self, event_loop: &ActiveEventLoop) {
        let Some(change) = &mut self.window.on_close_request else {
            event_loop.exit();
            return;
        };
        change(&mut self.ui);
        if let Some(Opened { surface, .. }) = &self.opened {
            surface.window().request_redraw();
        }
    }

    /// Close the window after an error, or if the condition passed to
    /// [`AppWindow::close_when`] is true.
    fn finish(&mut self, event_loop: &ActiveEventLoop, result: Result<(), RunError>) {
        let is_err = result.is_err();
        if is_err {
            self.result = result;
        }
        if is_err || (self.window.close_when)(&self.ui) {
            event_loop.exit();
            // The event loop only exits after another event, so send one.
            // This can only fail if the event loop is already gone.
            let _ = self.proxy.send_event(());
        }
    }
}

impl<U: Ui<K>, K: Kit> ApplicationHandler for Runtime<'_, U, K>
where
    K::Input: From<MouseInput>,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.opened.is_none() {
            let opened = self.open(event_loop);
            let result = opened.map(|opened| self.opened = Some(opened));
            self.finish(event_loop, result);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let result = match event {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::CloseRequested => {
                self.request_close(event_loop);
                Ok(())
            }
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => {
                if let Some(Opened { surface, .. }) = &self.opened {
                    surface.window().request_redraw();
                }
                return;
            }
            _ => return,
        };
        self.finish(event_loop, result);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.handle_input();
        self.make_changes();
        self.finish(event_loop, Ok(()));
    }
}
