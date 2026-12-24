//! Choice of a store, a binding and input devices.

use expie_input::{InputResponse, InputStore};
use expie_layout::LayoutStore;
use expie_paint::PaintStore;
use expie_text::TextStore;

use crate::{UiFrame, UiStore};

/// A *kit* is the choice of a [`Store`] and a [`Binding`] shared by all terms
/// of a user interface.
///
/// A term may only lower information that the store has a place for, and only
/// emit effects that the binding is able to encode. Terms express this through
/// bounds, i.e. a term that paints requires a store which contains a
/// [`PaintStore`]. Since a tree of terms is lowered to a single store, that
/// store must satisfy the bounds of every term in the tree at once – including
/// those that come from unrelated crates.
///
/// None of these crates can provide such a store, as each is only aware of its
/// own requirements. The application is the first place where all requirements
/// are known, so it is the application that defines the kit.
///
/// This has two implications:
///   - A [`View`] that is generic over the kit can be used in any application
///     whose kit satisfies its bounds, without knowing what else the kit
///     contains;
///   - An application that uses terms with additional requirements has to
///     define its own store, and provide access to each of its parts.
///
/// While the latter requires some wiring, it is written once per application,
/// and a missing part is reported at compile time. This is the accepted
/// trade-off. Applications with no additional requirements may use
/// [`AllInputs`].
///
/// # Input devices
///
/// [`UiStore`] has no part for input devices, such as the mouse. Each kit
/// chooses which devices it supports, and is responsible for:
///   - Keeping the state of each device, e.g. the position of the mouse. A
///     store can't keep it, as a new store is created for each pass;
///   - Adding that state to each new store in [`Self::store`], so that terms
///     can read it;
///   - Turning input into effects, by calling the handlers of the [`UiFrame`]
///     that is currently shown.
///
/// A term that reads the state of a device requires a store which contains that
/// state. Using such a term with a kit that does not support the device is
/// reported at compile time.
///
/// [`Store`]: Self::Store
/// [`Binding`]: Self::Binding
/// [`View`]: crate::View
/// [`AllInputs`]: crate::AllInputs
pub trait Kit: Sized + 'static {
    /// The [`Host::Store`] of a host that uses this kit.
    ///
    /// It has to contain the [`UiStore`] passed to [`Self::store`], and give it
    /// back once the pass is over.
    ///
    /// All parts can be read. Parts that collect information from terms can
    /// also be written to.
    ///
    /// [`Host::Store`]: expie_elab::Host::Store
    type Store<'id>: Into<UiStore<'id>>
        + AsRef<LayoutStore<'id>>
        + AsMut<LayoutStore<'id>>
        + AsRef<PaintStore<'id>>
        + AsMut<PaintStore<'id>>
        + AsRef<TextStore>
        + AsRef<InputStore>
        + AsMut<InputStore>;

    /// The [`EffectDialect::Binding`] of a dialect that uses this kit.
    ///
    /// Kits with events from several crates use an enum with a variant for each
    /// crate, as described by [`Event`].
    ///
    /// [`EffectDialect::Binding`]: expie_elab::EffectDialect::Binding
    /// [`Event`]: expie_input::event::Event
    type Binding<E>;

    /// Input that can be handled by the devices of this kit.
    type Input;

    /// Create the store of a new pass, which has to contain `ui`.
    fn store<'id>(&self, ui: UiStore<'id>) -> Self::Store<'id>;

    /// The [`EffectDialect::map_effect`] of a dialect that uses this kit.
    ///
    /// [`EffectDialect::map_effect`]: expie_elab::EffectDialect::map_effect
    fn map_effect<Old, New, F>(binding: Self::Binding<Old>, map: F) -> Self::Binding<New>
    where
        Old: 'static,
        New: 'static,
        F: Clone + Fn(Old) -> New + 'static;

    /// Handle input using the frame that is currently shown.
    fn handle_input<E: 'static>(
        &mut self,
        input: Self::Input,
        shown: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E>;

    /// Continue gestures that are handled once per frame, such as a drag.
    ///
    /// Called before the next frame is built. Returns the effects of the
    /// handlers that were called.
    fn continue_input<E: 'static>(&mut self, shown: &UiFrame<Self::Binding<E>>) -> Vec<E>;

    /// Update the devices before the `next` frame replaces the one that is
    /// currently `shown`, if any.
    ///
    /// The next frame may have a different layout, so another area could now be
    /// under the mouse, and areas that are being pressed could be gone. If
    /// [`InputResponse::redraw`] is `true`, the next frame is built again
    /// before it is shown.
    fn replace_frame<E: 'static>(
        &mut self,
        shown: Option<&UiFrame<Self::Binding<E>>>,
        next: &UiFrame<Self::Binding<E>>,
    ) -> InputResponse<E>;
}
