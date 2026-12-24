//! Store with the parts used by all user interfaces.

use expie_input::InputStore;
use expie_layout::LayoutStore;
use expie_paint::PaintStore;
use expie_text::TextStore;

/// Store with the parts required by the terms of `expie`.
///
/// Created by the [`UiHost`] for each pass, and wrapped by [`Kit::store`].
///
/// A store that contains a `UiStore` can provide access to a part by calling
/// the same method of the `UiStore`.
///
/// [`UiHost`]: crate::UiHost
/// [`Kit::store`]: crate::Kit::store
#[derive(Debug)]
pub struct UiStore<'id> {
    /// Layout part of the store.
    pub(crate) layout: LayoutStore<'id>,
    /// Paint part of the store.
    pub(crate) paint: PaintStore<'id>,
    /// Text part of the store.
    pub(crate) text: TextStore,
    /// Input part of the store.
    pub(crate) input: InputStore,
}

/// Implement access to a part of the [`UiStore`].
macro_rules! impl_part {
    ($trait:ident::$method:ident for $field:ident: $part:ty) => {
        impl<'id> $trait<$part> for UiStore<'id> {
            impl_part!(@$method $field: $part);
        }
    };
    (@as_ref $field:ident: $part:ty) => {
        fn as_ref(&self) -> &$part {
            &self.$field
        }
    };
    (@as_mut $field:ident: $part:ty) => {
        fn as_mut(&mut self) -> &mut $part {
            &mut self.$field
        }
    };
}

impl_part!(AsRef::as_ref for layout: LayoutStore<'id>);
impl_part!(AsMut::as_mut for layout: LayoutStore<'id>);
impl_part!(AsRef::as_ref for paint: PaintStore<'id>);
impl_part!(AsMut::as_mut for paint: PaintStore<'id>);
impl_part!(AsRef::as_ref for text: TextStore);
impl_part!(AsRef::as_ref for input: InputStore);
impl_part!(AsMut::as_mut for input: InputStore);
