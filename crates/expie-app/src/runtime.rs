//! Event loop that runs a window.

use std::sync::Arc;

use expie_paint::{kurbo::Size, peniko::color::palette::css};
use expie_ui::{Kit, Screen, Ui, WindowInfo};
use expie_window::{
    Renderer, Surface,
    winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, EventLoop},
        window::{Window, WindowId},
    },
};

use crate::{AppWindow, error::RunError};

/// Open a window, and wait until it is closed.
pub(crate) fn run<U: Ui<K>, K: Kit + Default>(
    mut window: AppWindow<'_, U, K>,
) -> Result<(), RunError> {
    let event_loop = EventLoop::new()?;
    let renderer = Renderer::new()?;
    let mut runtime = Runtime {
        ui: (window.open)(),
        screen: Screen::default(),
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
}

/// Runs a window until it is closed.
struct Runtime<U: Ui<K>, K: Kit> {
    /// The user interface shown by the window.
    ui: U,
    /// Builds the view and handles input.
    screen: Screen<U, K>,
    /// Graphics state.
    renderer: Renderer,
    /// The window, if it is open.
    opened: Option<Opened>,
    /// Returned by [`AppWindow::run`] once the window is closed.
    result: Result<(), RunError>,
}

impl<U: Ui<K>, K: Kit> Runtime<U, K> {
    /// Open the window.
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Opened, RunError> {
        let attributes = Window::default_attributes();
        let window = Arc::new(event_loop.create_window(attributes)?);
        let surface = self.renderer.create_surface(window)?;
        Ok(Opened { surface })
    }

    /// Build the view and show it.
    fn draw(&mut self) -> Result<(), RunError> {
        let Some(Opened { surface }) = &mut self.opened else {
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
        self.renderer.present(surface, scene, css::BLACK)?;
        Ok(())
    }

    /// Close the window after an error.
    fn finish(&mut self, event_loop: &ActiveEventLoop, result: Result<(), RunError>) {
        if result.is_err() {
            self.result = result;
            event_loop.exit();
        }
    }
}

impl<U: Ui<K>, K: Kit> ApplicationHandler for Runtime<U, K> {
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
                event_loop.exit();
                Ok(())
            }
            WindowEvent::Resized(_) | WindowEvent::Occluded(false) => {
                if let Some(Opened { surface }) = &self.opened {
                    surface.window().request_redraw();
                }
                return;
            }
            _ => return,
        };
        self.finish(event_loop, result);
    }
}
