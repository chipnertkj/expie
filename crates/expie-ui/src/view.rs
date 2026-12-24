//! Terms that can be shown by a user interface.

use expie_elab::Term;

use crate::{AllInputs, Kit, UiDialect, UiHost};

/// [`Term`] that can be shown by a user interface, emitting messages of type
/// `M`.
///
/// Functions that return a part of a user interface use `View` as their return
/// type. All terms that can be lowered for a [`UiHost`] implement it.
///
/// # Examples
///
/// ```
/// # use expie_input::term_prelude::*;
/// # use expie_layout::term_prelude::*;
/// # use expie_mouse::term_prelude::*;
/// # use expie_paint::{peniko::color::palette::css, term_prelude::*};
/// # use expie_text::term_prelude::*;
/// # use expie_ui::View;
/// /// Button that emits a message when it is clicked.
/// fn button<'id, M: Clone + 'static>(label: &'static str, msg: M) -> impl View<'id, M> {
///     let face = move |mouse: MouseState| {
///         let color = if mouse.hovered { css::GRAY } else { css::DIM_GRAY };
///         (rounded(4).fill(color), align().child(text(label)))
///     };
///     frame(80, 24).child(area().contents(face).on_mouse_click(msg))
/// }
/// ```
///
/// Functions that return `impl View<'id, M, K>` are generic over the [`Kit`],
/// so they can be used by applications that define their own kit.
pub trait View<'id, M, K: Kit = AllInputs>: Term<'id, UiHost<K>, UiDialect<K>, M> {}

impl<'id, M, K: Kit, T: Term<'id, UiHost<K>, UiDialect<K>, M>> View<'id, M, K> for T {}
