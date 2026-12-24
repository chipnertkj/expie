//! Graphics state shared by all windows.

use std::{collections::HashMap, fmt, sync::Arc};

use vello::{
    AaConfig, AaSupport, RenderParams, RendererOptions, Scene,
    peniko::Color,
    util::{DeviceHandle, RenderContext, RenderSurface},
    wgpu::{
        self, Backends, CurrentSurfaceTexture, PresentMode, SurfaceTexture, TextureViewDescriptor,
    },
};
use winit::window::Window;

use crate::{Surface, error::RenderError};

/// Backends to try, starting from the most preferred.
///
/// On Windows, instances with multiple backends were observed to terminate the
/// process when a surface is dropped, so each one gets its own instance.
// PERF: Vulkan goes first on Windows, as setting up shaders took 0.2-0.9 s with
// it, compared to 2.7-6 s with DX12.
const BACKENDS: &[Backends] = if cfg!(windows) {
    &[Backends::VULKAN, Backends::DX12]
} else {
    &[Backends::PRIMARY]
};

/// Draws vello scenes to any number of windows.
///
/// Apps should create one renderer and use it for all of their windows.
pub struct Renderer {
    /// Graphics instance and its devices.
    context: RenderContext,
    /// Vello state for each device in [`Self::context`] that is in use.
    renderers: HashMap<usize, vello::Renderer>,
}

impl fmt::Debug for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer").finish_non_exhaustive()
    }
}

impl Renderer {
    /// Set up graphics using the default device.
    ///
    /// The backend and device can be chosen with the `WGPU_BACKEND` and
    /// `WGPU_ADAPTER_NAME` environment variables.
    ///
    /// Blocks until the device is ready.
    ///
    /// # Errors
    /// - [`RenderError::NoDevice`] if there is no device to use.
    /// - [`RenderError::Vello`] if shaders can't be set up on that device.
    pub fn new() -> Result<Self, RenderError> {
        let from_env = Backends::from_env();
        let backends = from_env.as_ref().map_or(BACKENDS, std::slice::from_ref);
        let (context, device) = backends
            .iter()
            .find_map(|&backends| {
                let mut context = new_context(backends);
                let device = pollster::block_on(context.device(None))?;
                Some((context, device))
            })
            .ok_or(RenderError::NoDevice)?;
        let mut this = Self {
            context,
            renderers: HashMap::new(),
        };
        this.prepare_device(device)?;
        Ok(this)
    }

    /// Prepare a window for drawing.
    ///
    /// # Errors
    /// [`RenderError::Vello`] if the window or its device is not supported.
    pub fn create_surface(&mut self, window: Arc<Window>) -> Result<Surface, RenderError> {
        let target = self.create_target(&window)?;
        Ok(Surface {
            window,
            target: Some(target),
        })
    }

    /// Draw `scene` over `base_color` and show the result in the window.
    ///
    /// Waits for the display if frames are presented faster than it refreshes.
    ///
    /// The result always has the current size of the window. Apps should
    /// request a redraw when the window is resized or becomes visible, as
    /// nothing is drawn while it is hidden.
    ///
    /// If the window is not ready, the frame is skipped and a redraw is
    /// requested.
    ///
    /// Returns `false` if the window is hidden. Apps that draw all the time
    /// should then stop until the window becomes visible, as drawing to a
    /// hidden window does not wait for the display.
    ///
    /// # Errors
    /// - [`RenderError::Validation`] if the window can't be drawn to.
    /// - [`RenderError::Vello`] if drawing the scene fails.
    pub fn present(
        &mut self,
        surface: &mut Surface,
        scene: &Scene,
        base_color: Color,
    ) -> Result<bool, RenderError> {
        let Surface { window, target } = surface;
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        let current = match target.take() {
            Some(current) => current,
            None => self.create_target(window)?,
        };
        let current = target.insert(current);
        // PERF: Resizing is slow, so do it once per frame instead of once per
        // resize event.
        if [current.config.width, current.config.height] != [size.width, size.height] {
            let context = &self.context;
            context.resize_surface(current, size.width, size.height);
        }
        let frame = match acquire(&self.context, current)? {
            Acquired::Frame(frame) => frame,
            Acquired::Hidden => return Ok(false),
            Acquired::Retry => {
                window.request_redraw();
                return Ok(true);
            }
            Acquired::Lost => {
                // A window can only have one target at a time, so drop this one
                // before the next frame creates another.
                *target = None;
                window.request_redraw();
                return Ok(true);
            }
        };
        let target = current;
        let DeviceHandle { device, queue, .. } = &self.context.devices[target.dev_id];
        let renderer = self
            .renderers
            .get_mut(&target.dev_id)
            .ok_or(RenderError::NoDevice)?;
        let params = RenderParams {
            base_color,
            width: target.config.width,
            height: target.config.height,
            antialiasing_method: AaConfig::Area,
        };
        renderer.render_to_texture(device, queue, scene, &target.target_view, &params)?;
        // Vello draws using compute shaders, which can't write to the window
        // directly.
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let view = frame.texture.create_view(&TextureViewDescriptor::default());
        let blitter = &target.blitter;
        blitter.copy(device, &mut encoder, &target.target_view, &view);
        queue.submit([encoder.finish()]);
        window.pre_present_notify();
        queue.present(frame);
        Ok(true)
    }

    /// Create the graphics state for a window and prepare its device.
    fn create_target(
        &mut self,
        window: &Arc<Window>,
    ) -> Result<RenderSurface<'static>, RenderError> {
        let size = window.inner_size();
        let target = pollster::block_on(self.context.create_surface(
            Arc::clone(window),
            // Minimized windows have no size, but the target needs one.
            size.width.max(1),
            size.height.max(1),
            PresentMode::AutoVsync,
        ))?;
        self.prepare_device(target.dev_id)?;
        Ok(target)
    }

    /// Set up vello for a device in [`Self::context`], unless already done.
    fn prepare_device(&mut self, device: usize) -> Result<(), RenderError> {
        if !self.renderers.contains_key(&device) {
            let options = RendererOptions {
                // PERF: Every supported method adds shaders to compile here.
                antialiasing_support: AaSupport::area_only(),
                ..RendererOptions::default()
            };
            let handle = &self.context.devices[device];
            let renderer = vello::Renderer::new(&handle.device, options)?;
            self.renderers.insert(device, renderer);
        }
        Ok(())
    }
}

/// Create a [`RenderContext`] that uses only the given backends.
fn new_context(backends: Backends) -> RenderContext {
    let descriptor = wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
    };
    RenderContext {
        instance: wgpu::Instance::new(descriptor),
        devices: vec![],
    }
}

/// Outcome of asking a window for the next frame to draw to.
enum Acquired {
    /// The frame can be drawn to.
    Frame(SurfaceTexture),
    /// There is no frame yet, but asking again should work.
    Retry,
    /// The graphics state of the window is gone and has to be created again.
    Lost,
    /// The window is not visible.
    Hidden,
}

/// Ask for the next frame to draw to.
fn acquire(context: &RenderContext, target: &RenderSurface<'_>) -> Result<Acquired, RenderError> {
    Ok(match target.surface.get_current_texture() {
        CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
            Acquired::Frame(frame)
        }
        CurrentSurfaceTexture::Outdated => {
            context.configure_surface(target);
            Acquired::Retry
        }
        CurrentSurfaceTexture::Timeout => Acquired::Retry,
        CurrentSurfaceTexture::Lost => Acquired::Lost,
        CurrentSurfaceTexture::Occluded => Acquired::Hidden,
        CurrentSurfaceTexture::Validation => return Err(RenderError::Validation),
    })
}
