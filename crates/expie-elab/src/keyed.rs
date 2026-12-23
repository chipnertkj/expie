//! Nodes identified by a key.

use std::hash::Hash;

use crate::{EffectDialect, Host, PassCx, Place, Term, TermIter};

/// [`Term`] that identifies its nodes by a key.
#[derive(Debug, Clone)]
pub struct Keyed<K, T> {
    /// Key that identifies the term.
    pub key: K,
    /// The identified term.
    pub term: T,
}

/// Build a [`Keyed`], identifying the nodes of `term` by `key` within their
/// collection.
///
/// # Keyed
/// A [`Term`] that keeps the [`StableId`]s of all nodes registered by `term`
/// when items of the surrounding collection are added, removed or reordered.
///
/// The key replaces the position of an item in a collection. It has to be used
/// directly on the item, or on a wrapper of the item with a single child. Keys
/// are compared within a single collection. Terms that repeat a key are told
/// apart by their order.
///
/// See [`each`] for creating a list of keyed terms.
///
/// [`StableId`]: crate::StableId
#[must_use = "constructor"]
pub const fn keyed<K, T>(key: K, term: T) -> Keyed<K, T> {
    Keyed { key, term }
}

/// [`Term`] that identifies its nodes by a key in the whole hierarchy.
#[derive(Debug, Clone)]
pub struct GlobalKeyed<K, T> {
    /// Key that identifies the term.
    pub key: K,
    /// The identified term.
    pub term: T,
}

/// Build a [`GlobalKeyed`], identifying the nodes of `term` by `key` in the
/// whole hierarchy.
///
/// # Global key
/// A [`Term`] that keeps the [`StableId`]s of all nodes registered by `term`
/// when they move to a different part of the hierarchy.
///
/// Equal keys describe the same nodes, even if their types are different. An
/// app can use a single enum for all of its global keys to keep them apart.
/// Terms that repeat a key within a pass are told apart by their order.
///
/// # Examples
///
/// ```
/// use expie_elab::term_prelude::*;
///
/// #[derive(Hash)]
/// enum GlobalId {
///     Track(u32),
///     Clip(u32),
/// }
///
/// # let (strip, waveform) = ((), ());
/// let track = global_key(GlobalId::Track(7), strip);
/// let clip = global_key(GlobalId::Clip(7), waveform);
/// ```
///
/// [`StableId`]: crate::StableId
#[must_use = "constructor"]
pub const fn global_key<K, T>(key: K, term: T) -> GlobalKeyed<K, T> {
    GlobalKeyed { key, term }
}

/// Build a [`Keyed`] term for each of the `items`.
///
/// # Examples
///
/// ```
/// use expie_elab::term_prelude::*;
///
/// struct Track {
///     id: u32,
/// }
///
/// # let strip = |track: &Track| ();
/// let tracks = [Track { id: 4 }, Track { id: 7 }];
/// let strips = each(&tracks, |track| track.id, |track| strip(track));
/// let keys: Vec<_> = strips.into_iter().map(|strip| strip.key).collect();
/// assert_eq!(keys, [4, 7]);
/// ```
#[must_use = "constructor"]
pub fn each<I, K, T>(
    items: impl IntoIterator<Item = I>,
    mut key: impl FnMut(&I) -> K,
    mut term: impl FnMut(I) -> T,
) -> TermIter<impl Iterator<Item = Keyed<K, T>>> {
    let items = items.into_iter();
    TermIter(items.map(move |item| keyed(key(&item), term(item))))
}

impl<'id, H, D, E, K, T> Term<'id, H, D, E> for Keyed<K, T>
where
    K: Hash,
    T: Term<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        let place = cx.place().keyed(self.key);
        cx.with_unique_place(place, |cx| self.term.lower(cx));
    }
}

impl<'id, H, D, E, K, T> Term<'id, H, D, E> for GlobalKeyed<K, T>
where
    K: Hash,
    T: Term<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        let place = Place::global(self.key);
        cx.with_unique_place(place, |cx| self.term.lower(cx));
    }
}
