//! Nodes identified by a key.

use std::hash::Hash;

use crate::{EffectDialect, Host, PassCx, Term};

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
/// assert_eq!(strips[1].key, 7);
/// ```
pub fn each<I, K, T>(
    items: impl IntoIterator<Item = I>,
    key: impl Fn(&I) -> K,
    term: impl Fn(I) -> T,
) -> Vec<Keyed<K, T>> {
    let items = items.into_iter();
    items.map(|item| keyed(key(&item), term(item))).collect()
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
