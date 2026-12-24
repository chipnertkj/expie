//! Choice of a store and a binding.

use expie_input::InputStore;
use expie_layout::LayoutStore;
use expie_paint::PaintStore;
use expie_text::TextStore;

use crate::UiStore;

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
}
