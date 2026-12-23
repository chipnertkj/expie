//! Window contents that can be drawn to.

use std::sync::Arc;

use vello::util::RenderSurface;
use winit::window::Window;

/// Contents of a single [`Window`].
///
/// Created by [`Renderer::create_surface`].
///
/// [`Renderer::create_surface`]: crate::Renderer::create_surface
#[derive(Debug)]
pub struct Surface {
    /// The window that the contents are shown in.
    pub(crate) window: Arc<Window>,
    /// Graphics state for presenting to the window.
    ///
    /// [`None`] if it was lost and has to be created again.
    pub(crate) target: Option<RenderSurface<'static>>,
}

impl Surface {
    /// The window that the contents are shown in.
    #[must_use = "getter"]
    pub const fn window(&self) -> &Arc<Window> {
        &self.window
    }
}
