//! Dependency registry for known propagation.

use std::collections::HashMap;

use expie_elab::NodeId;

use crate::{ProtocolSlot, store::job::JobId};

/// Dependency key for a known coordinate fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::store) struct KnownKey<'id> {
    /// The node to watch for known coordinate changes.
    pub node: NodeId<'id>,
    /// The target slot of the watched dependency.
    pub slot: ProtocolSlot,
}

/// Listeners that should wake when a known coordinate becomes set.
#[derive(Debug, Clone, Default)]
pub(in crate::store) struct KnownDeps<'id> {
    /// A mapping between known keys and their dependent jobs.
    by_key: HashMap<KnownKey<'id>, Vec<JobId>>,
}

impl<'id> KnownDeps<'id> {
    /// Register `current` job to wake when `key` becomes known.
    pub(in crate::store) fn watch(&mut self, key: KnownKey<'id>, current: JobId) {
        self.by_key.entry(key).or_default().push(current);
    }

    /// Jobs registered to wake when `key` becomes known (empty if none).
    #[must_use = "getter"]
    pub(in crate::store) fn listeners(&self, key: KnownKey<'id>) -> &[JobId] {
        self.by_key.get(&key).map_or_default(Vec::as_slice)
    }
}
