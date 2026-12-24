//! User interface of an app.

use expie_paint::kurbo::Size;

use crate::{AllInputs, Kit, View};

/// User interface that follows [The Elm Architecture], where `Self` is the
/// model.
///
/// # Examples
///
/// ```
/// # use expie_input::term_prelude::*;
/// # use expie_layout::term_prelude::*;
/// # use expie_mouse::term_prelude::*;
/// # use expie_paint::{peniko::color::palette::css, term_prelude::*};
/// # use expie_ui::{Ui, View, WindowInfo};
/// struct Light {
///     on: bool,
/// }
///
/// #[derive(Clone)]
/// enum Msg {
///     Toggle,
/// }
///
/// impl Ui for Light {
///     type Msg = Msg;
///
///     fn update(&mut self, msg: Msg) {
///         match msg {
///             Msg::Toggle => self.on = !self.on,
///         }
///     }
///
///     fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, Msg> {
///         let color = if self.on { css::GOLD } else { css::DIM_GRAY };
///         let light = move |()| rounded(20).fill(color);
///         let light = area().contents(light).on_mouse_click(Msg::Toggle);
///         frame(40, 40).child(light)
///     }
/// }
/// ```
///
/// [The Elm Architecture]: https://guide.elm-lang.org/architecture/
pub trait Ui<K: Kit = AllInputs> {
    /// Message emitted by the view.
    type Msg: 'static;

    /// Update the model in response to a message.
    fn update(&mut self, msg: Self::Msg);

    /// Build the view of the model.
    ///
    /// The view is placed in the top left corner of the window. A term that
    /// fills its parent, such as [`align`], fills the window.
    ///
    /// [`align`]: expie_layout::term::align
    fn view<'id>(&self, window: &WindowInfo) -> impl View<'id, Self::Msg, K>;
}

/// Properties of the window that a view is shown in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowInfo {
    /// Size of the contents of the window, in [`SceneUnit`]s.
    ///
    /// [`SceneUnit`]: expie_layout::primitive::unit::SceneUnit
    pub size: Size,
    /// The [`SceneScale`] of the window.
    ///
    /// [`SceneScale`]: expie_layout::primitive::unit::SceneScale
    pub scale: f64,
}
