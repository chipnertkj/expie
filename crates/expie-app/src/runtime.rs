//! Event loop that runs a window.

use std::sync::Arc;

use expie_mouse::{MouseListener, input::MouseInput};
use expie_paint::kurbo::Size;
use expie_ui::{Kit, Ui, WindowInfo};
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
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    AppWindow,
    content::{self, Content},
    error::RunError,
};

/// Open the window described by `app`, and wait until the window is closed.
///
/// Has to be called on the main thread. See [`window`] for an example.
///
/// # Errors
/// If the window can't be opened, or if its contents can't be drawn. See
/// [`RunError`] for all of the reasons.
///
/// [`window`]: crate::window()
pub fn run<U, S, K>(app: impl Fn() -> AppWindow<U, S>) -> Result<(), RunError>
where
    U: Ui<K> + 'static,
    S: Serialize + DeserializeOwned + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    let event_loop = EventLoop::new()?;
    let renderer = Renderer::new()?;
    let proxy = event_loop.create_proxy();
    let mut runtime = Runtime {
        content: content::open(app(), proxy.clone()),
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
struct Runtime {
    /// Contents and behavior of the window.
    content: Box<dyn Content>,
    /// Wakes the event loop.
    proxy: EventLoopProxy<()>,
    /// Graphics state.
    renderer: Renderer,
    /// The window, if it is open.
    opened: Option<Opened>,
    /// Returned by [`run`] once the window is closed.
    result: Result<(), RunError>,
}

impl Runtime {
    /// Open the window.
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Opened, RunError> {
        let mut attributes = Window::default_attributes().with_title(self.content.title());
        if let Some(Size { width, height }) = self.content.size() {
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
        let background = self.content.background();
        let scene = self.content.build(info)?;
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
            if self.content.input(input) {
                window.request_redraw();
            }
        }
    }

    /// Draw the window again.
    fn redraw(&self) {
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
        if is_err || self.content.is_finished() {
            event_loop.exit();
            // The event loop only exits after another event, so send one.
            // This can only fail if the event loop is already gone.
            let _ = self.proxy.send_event(());
        }
    }
}

impl ApplicationHandler for Runtime {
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
                if self.content.request_close() {
                    event_loop.exit();
                    return;
                }
                self.redraw();
                Ok(())
            }
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => {
                self.redraw();
                return;
            }
            _ => return,
        };
        self.finish(event_loop, result);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.handle_input();
        if self.content.make_changes() {
            self.redraw();
        }
        self.finish(event_loop, Ok(()));
    }
}
