//! User interface without a window.

use expie_elab::{Effects, trait_prelude::*};
use expie_input::InputResponse;
use expie_layout::{
    primitive::{
        IntoLength as _,
        unit::{Ppi, SceneMetrics, SceneScale},
    },
    term::frame,
};
use expie_paint::Scene;

use crate::{AllInputs, Kit, Ui, UiDialect, UiFrame, UiHost, WindowInfo, error::BuildError};

/// Runs a [`Ui`] in a window that is managed by the caller.
///
/// The caller passes on the input that the window receives, and draws the
/// [`Scene`] returned by [`Self::build`]. Use this to add a user interface to
/// an application with its own event loop, or to test one without opening a
/// window.
///
/// # Examples
///
/// ```
/// # use expie_layout::term_prelude::*;
/// # use expie_paint::{kurbo::Size, peniko::color::palette::css, term_prelude::*};
/// # use expie_ui::{Screen, Ui, View, WindowInfo};
/// struct Light {
///     on: bool,
/// }
///
/// impl Ui for Light {
///     type Msg = ();
///
///     fn update(&mut self, (): ()) {
///         self.on = !self.on;
///     }
///
///     fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, ()> {
///         let color = if self.on { css::GOLD } else { css::BLACK };
///         frame(20, 20).child(rounded(10).fill(color))
///     }
/// }
///
/// let mut light = Light { on: true };
/// let mut screen = Screen::default();
/// let window = WindowInfo {
///     size: Size::new(100., 100.),
///     scale: 1.,
/// };
/// let scene = screen.build(&mut light, window)?;
/// # Ok::<(), expie_ui::error::BuildError>(())
/// ```
#[derive(derive_more::Debug)]
pub struct Screen<U: Ui<K>, K: Kit = AllInputs> {
    /// Host that the view is lowered for.
    pub host: UiHost<K>,
    /// The frame that is currently shown.
    shown: Option<UiFrame<K::Binding<U::Msg>>>,
}

impl<U: Ui<K>, K: Kit + Default> Default for Screen<U, K> {
    fn default() -> Self {
        Self::new(UiHost::default())
    }
}

impl<U: Ui<K>, K: Kit> Screen<U, K> {
    /// Create a screen that shows nothing yet.
    #[must_use = "constructor"]
    pub const fn new(host: UiHost<K>) -> Self {
        Self { host, shown: None }
    }

    /// Pass input to the current view of `ui`.
    ///
    /// Returns `true` if the view has to be built again. Movement during a drag
    /// is only handled by [`Self::build`], which combines all movement since
    /// the last frame.
    pub fn input(&mut self, ui: &mut U, input: K::Input) -> bool {
        let Some(shown) = &self.shown else {
            return false;
        };
        let response = self.host.kit.handle_input(input, shown);
        for msg in response.effects {
            ui.update(msg);
        }
        response.redraw
    }

    /// Build the view of `ui`, and return a scene to draw in the window.
    ///
    /// Input is handled by this view until the next call of this method, so
    /// draw the scene right away.
    ///
    /// # Errors
    /// If the view can't be drawn. Input is still handled by the last view that
    /// could be drawn.
    pub fn build(&mut self, ui: &mut U, window: WindowInfo) -> Result<&Scene, BuildError> {
        /// Number of times to repeat a frame. Without a limit, an area that
        /// moves away from the mouse once it is hovered would repeat the frame
        /// forever.
        const MAX_REPEATS: usize = 2;
        if let Some(shown) = &self.shown {
            for msg in self.host.kit.continue_input(shown) {
                ui.update(msg);
            }
        }
        let mut next = self.build_once(ui, window)?;
        for _ in 0..MAX_REPEATS {
            let kit = &mut self.host.kit;
            let InputResponse { effects, redraw } = kit.replace_frame(self.shown.as_ref(), &next);
            if !redraw {
                break;
            }
            for msg in effects {
                ui.update(msg);
            }
            next = self.build_once(ui, window)?;
        }
        Ok(&self.shown.insert(next).scene)
    }

    /// Build the view for the current state of `ui`.
    fn build_once(
        &mut self,
        ui: &U,
        window: WindowInfo,
    ) -> Result<UiFrame<K::Binding<U::Msg>>, BuildError> {
        let WindowInfo { size, scale } = window;
        // Layout has less precision, so get back to whole pixels.
        let size = (size * scale).round();
        #[expect(clippy::cast_possible_truncation, reason = "layout uses f32")]
        let [width, height, scale] = [size.width, size.height, scale].map(|value| value as f32);
        self.host.scene_metrics = SceneMetrics {
            scene_scale: SceneScale(scale),
            ppi: Ppi(96. * scale),
        };
        self.host
            .scope(|mut pass, mut effects: Effects<UiDialect<K>, U::Msg>| {
                pass.cx(&mut effects, |mut cx| {
                    let contents = frame(width.px(), height.px());
                    contents.child(ui.view(&window)).lower(&mut cx);
                });
                pass.finalize(effects)
            })
    }
}
