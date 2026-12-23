//! Term placed within a [`Text`].
//!
//! [`Text`]: crate::term::Text

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutStore, LayoutVar, Rule, Sizing, TermInfo, helpers,
    primitive::{Axes, Axis, aa_offset},
};
use expie_solver::{LinearEq, Seed};
use parley::VerticalAlign;

use crate::{
    arrange::InlineNode,
    item::{TextCx, TextItem},
};

/// Term placed within a [`Text`].
///
/// [`Text`]: crate::term::Text
#[derive(Debug, Clone)]
pub struct Inline<C> {
    /// The term to place.
    pub child: C,
    /// Vertical position within the line.
    pub vertical_align: VerticalAlign,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build an [`Inline`], a [`TextItem`] that contains a layout term.
///
/// The term takes up space in the text as if it was a single character, and is
/// drawn on top of the text. It must have a size of its own.
///
/// The bottom of the term is on the same height as the bottom of letters. Use
/// [`Inline::vertical_align`] to change this.
///
/// # Examples
///
/// ```
/// use expie_layout::term_prelude::*;
/// use expie_text::term_prelude::*;
///
/// let label = text(("Score ", inline(frame(16, 16)), " 20")).bold();
/// # let _ = label;
/// ```
#[must_use = "constructor"]
#[track_caller]
pub const fn inline<C>(child: C) -> Inline<C> {
    Inline {
        child,
        vertical_align: VerticalAlign::BASELINE,
        location: Location::caller(),
    }
}

impl<C> Inline<C> {
    /// Set the vertical position of the term within its line.
    #[must_use = "builder"]
    pub const fn vertical_align(mut self, align: VerticalAlign) -> Self {
        self.vertical_align = align;
        self
    }
}

impl<'id, H, D, E, C> TextItem<'id, H, D, E> for Inline<C>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>>,
    C: Term<'id, H, D, E>,
{
    fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            child,
            vertical_align,
            location,
        } = self;
        let index = cx.push_box();
        let text = cx.node();
        let item = cx.pass().register(None, |cx, node| {
            let info = TermInfo::new("inline", location, Axes::uniform(Sizing::Hug));
            cx.register_layout(node, info);
            helpers::bind_give_to_take(cx, node);
            child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            let store = store.as_mut();
            helpers::pin_children_to_give(store, hierarchy, node);
            store.with_rule(node, Rule::Hug, |store| {
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let size = helpers::take_size_along(node, axis);
                    match helpers::max_child_take_size(store, hierarchy, node, axis) {
                        Some(child) => store.push_constraint(LinearEq::between(size, child)),
                        None => store.push_constraint(Seed::zero(size)),
                    }
                }
            });
            let offset = aa_offset("inline-xoffset", "inline-yoffset");
            let offset = offset.map(|hint| store.alloc_local(node, hint));
            store.with_rule(
                text,
                Rule::Custom("places terms within its lines"),
                |store| {
                    let [text, node] = [text, node].map(LayoutVar::position_take);
                    store.extend_constraints([
                        LinearEq::eq_sum(node.x, [text.x, offset.x]),
                        LinearEq::eq_sum(node.y, [text.y, offset.y]),
                    ]);
                },
            );
            InlineNode {
                node,
                offset,
                index,
                vertical_align,
            }
        });
        cx.push_inline(item);
    }
}
