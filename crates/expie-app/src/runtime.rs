//! Event loop that runs a window.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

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

#[cfg(feature = "hot-reload")]
use crate::hot::HotReload;
use crate::{
    AppWindow,
    content::{self, Content},
    error::RunError,
};

/// Open the window described by `app`, and wait until the window is closed.
///
/// Has to be called on the main thread. See [`window`] for an example.
///
/// With the `hot-reload` feature enabled, `app` is called again each time the
/// code is replaced, and can't be a closure that captures variables. See
/// [`AppWindow::on_reload`].
///
/// # Errors
/// If the window can't be opened, or if its contents can't be drawn. See
/// [`RunError`] for all of the reasons.
///
/// [`window`]: crate::window()
pub fn run<F, U, S, K>(app: F) -> Result<(), RunError>
where
    F: Fn() -> AppWindow<U, S>,
    U: Ui<K> + 'static,
    S: Serialize + DeserializeOwned + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    let event_loop = EventLoop::new()?;
    let renderer = Renderer::new()?;
    let proxy = event_loop.create_proxy();
    let mut runtime = Runtime {
        content: Some(content::open(app(), proxy.clone())),
        #[cfg(feature = "hot-reload")]
        hot: HotReload::connect::<F, U, S, K>(app, proxy.clone()),
        #[cfg(feature = "hot-reload")]
        shows_error: false,
        proxy,
        renderer,
        opened: None,
        previous_frame: None,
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
    /// Contents and behavior of the window, or [`None`] if the app returned
    /// an error instead of using the new code.
    content: Option<Box<dyn Content>>,
    /// Replaces the code.
    #[cfg(feature = "hot-reload")]
    hot: HotReload,
    /// Whether [`Self::content`] was created to show an error, and was not
    /// drawn yet.
    #[cfg(feature = "hot-reload")]
    shows_error: bool,
    /// Wakes the event loop.
    proxy: EventLoopProxy<()>,
    /// Graphics state.
    renderer: Renderer,
    /// The window, if it is open.
    opened: Option<Opened>,
    /// When the previous frame was drawn, if that frame asked for another one.
    previous_frame: Option<Instant>,
    /// Returned by [`run`] once the window is closed.
    result: Result<(), RunError>,
}

impl Runtime {
    /// Open the window.
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Opened, RunError> {
        let mut attributes = Window::default_attributes();
        if let Some(content) = &self.content {
            attributes = attributes.with_title(content.title());
            if let Some(Size { width, height }) = content.size() {
                attributes = attributes.with_inner_size(LogicalSize { width, height });
            }
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        let mouse = MouseListener::new(&window, event_loop.owned_display_handle())?;
        let surface = self.renderer.create_surface(window)?;
        Ok(Opened { surface, mouse })
    }

    /// Build the view and show it.
    fn draw(&mut self) -> Result<(), RunError> {
        let previous_frame = self.previous_frame.take();
        let (Some(Opened { surface, .. }), Some(content)) = (&mut self.opened, &mut self.content)
        else {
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
        let now = Instant::now();
        let elapsed = previous_frame.map_or(Duration::ZERO, |previous| now - previous);
        let is_moving = content.advance(elapsed);
        let background = content.background();
        let scene = content.build(info)?;
        let is_visible = self.renderer.present(surface, scene, background)?;
        if is_moving && is_visible {
            self.previous_frame = Some(now);
            surface.window().request_redraw();
        }
        Ok(())
    }

    /// Handle all input received since the last call of this method.
    fn handle_input(&mut self) {
        let (Some(Opened { surface, mouse }), Some(content)) = (&self.opened, &mut self.content)
        else {
            return;
        };
        let window = surface.window();
        for input in mouse.inputs(window.scale_factor()) {
            if content.input(input) {
                window.request_redraw();
            }
        }
    }

    /// Use the new code, if the code of the app was changed.
    #[cfg(feature = "hot-reload")]
    fn reload(&mut self) -> Result<(), RunError> {
        if self.hot.update(&mut self.content)? {
            self.shows_error = false;
            if let (Some(Opened { surface, .. }), Some(content)) = (&self.opened, &self.content) {
                surface.window().set_title(content.title());
            }
            self.redraw();
        }
        Ok(())
    }

    /// Let the app show the error if `drawn` says that the view can't be drawn.
    ///
    /// # Errors
    /// If the app returns the error, if the view that shows the error can't be
    /// drawn either, or if `drawn` is a different error.
    #[cfg(feature = "hot-reload")]
    fn show_error(&mut self, drawn: Result<(), RunError>) -> Result<(), RunError> {
        match drawn {
            Err(RunError::Build(error)) if !self.shows_error => {
                self.hot.show_error(&mut self.content, error)?;
                self.shows_error = true;
                self.redraw();
                Ok(())
            }
            drawn => {
                self.shows_error = false;
                drawn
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
        let content = self.content.as_ref();
        if is_err || content.is_some_and(|content| content.is_finished()) {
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
            WindowEvent::RedrawRequested => {
                let result = self.draw();
                #[cfg(feature = "hot-reload")]
                let result = self.show_error(result);
                result
            }
            WindowEvent::CloseRequested => {
                let content = self.content.as_mut();
                if content.is_none_or(|content| content.request_close()) {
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
        let content = self.content.as_mut();
        if content.is_some_and(|content| content.make_changes()) {
            self.redraw();
        }
        #[cfg(feature = "hot-reload")]
        if let Err(error) = self.reload() {
            self.finish(event_loop, Err(error));
            return;
        }
        self.finish(event_loop, Ok(()));
    }
}
