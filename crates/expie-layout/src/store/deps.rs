//! Dependency registry for known propagation.

use std::collections::HashMap;

use expie_elab::NodeId;

use crate::AabbSlot;

/// Opaque listener identity.
/// TODO: usize identity maybe should change.
type ListenerIdentity = usize;

/// Dependency key for a known coordinate fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::store) struct KnownKey<'id> {
    /// The node to watch for known coordinate changes.
    pub node: NodeId<'id>,
    /// The target slot of the watched dependency.
    pub slot: AabbSlot,
}

/// Listeners that should wake when a known coordinate becomes set.
#[derive(Debug, Clone, Default)]
pub(in crate::store) struct KnownDeps<'id> {
    /// A mapping between known keys and their dependent listener IDs.
    by_key: HashMap<KnownKey<'id>, Vec<ListenerIdentity>>,
}

impl<'id> KnownDeps<'id> {
    /// Register `listener` to wake when `key` becomes known.
    pub(in crate::store) fn watch(&mut self, key: KnownKey<'id>, listener: ListenerIdentity) {
        self.by_key.entry(key).or_default().push(listener);
    }

    /// Listeners registered for `key` (empty if none).
    #[must_use = "getter"]
    pub(in crate::store) fn listeners(&self, key: KnownKey<'id>) -> &[ListenerIdentity] {
        self.by_key.get(&key).map_or_default(Vec::as_slice)
    }
}
