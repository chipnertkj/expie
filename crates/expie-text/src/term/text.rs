//! Text [`Term`] with a single style.

use std::{borrow::Cow, panic::Location};

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutVar, Rule, Sizing, TermInfo,
    primitive::{Axes, aa_size, unit::SceneUnit},
};
use expie_solver::Seed;

use crate::TextStore;

/// Default size of the font.
const FONT_SIZE: SceneUnit = SceneUnit(16.);

/// Text [`Term`] with a single style.
#[derive(Debug)]
pub struct Text<'id> {
    /// The text itself.
    pub content: Cow<'static, str>,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Text`].
///
/// # Text
/// A layout [`Term`] that takes the size of its text.
///
/// Lines are split at line breaks in `content`. The text is 16 scene units
/// tall and uses the font of the system's user interface.
#[must_use = "constructor"]
#[track_caller]
pub fn text<'id>(content: impl Into<Cow<'static, str>>) -> Text<'id> {
    Text {
        content: content.into(),
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Text<'id> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl<'id, H, D, E> Term<'id, H, D, E> for Text<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    H::Store<'id>: AsRef<TextStore>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            content,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let info = TermInfo::new("text", location, Axes::uniform(Sizing::Own));
            cx.register_layout(node, info);
            let font_size = FONT_SIZE.to_layout(cx.scene_metrics()).raw();
            let store: &TextStore = cx.store().as_ref();
            let lines = store.shape(&content, font_size);
            // Whole pixels keep the terms placed after the text sharp.
            let size = aa_size(lines.width().ceil(), lines.height().ceil());
            cx.with_rule(node, Rule::Size, |cx| {
                cx.extend_constraints(LayoutVar::size_take(node).merge(size, Seed::authorative));
            });
        });
    }
}
