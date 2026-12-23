//! Append-only log of newly bound variable keys.

/// Ordered record of variable keys bound during seeding and propagation.
#[derive(Debug, Clone)]
pub(in crate::solve) struct BindLog<K> {
    /// Bound keys in arrival order.
    keys: Vec<K>,
    /// Start index of keys not yet used for wake work.
    ///
    /// Stays in `0..=keys.len()`.
    wake_cursor: usize,
    /// Start index of keys not yet yielded by [`Self::drain`].
    ///
    /// Stays in `0..=keys.len()`.
    drain_cursor: usize,
}

impl<K> Default for BindLog<K> {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            wake_cursor: 0,
            drain_cursor: 0,
        }
    }
}

impl<K> BindLog<K> {
    /// Append a newly bound key.
    pub(in crate::solve) fn record(&mut self, key: K) {
        self.keys.push(key);
    }

    /// Slice of keys from [`Self::wake_cursor`] to the end of the log.
    #[must_use = "getter"]
    pub(in crate::solve) fn pending_wake(&self) -> &[K] {
        &self.keys[self.wake_cursor..]
    }

    /// Set [`Self::wake_cursor`] to the current length of the log.
    pub(in crate::solve) const fn advance_wake(&mut self) {
        self.wake_cursor = self.keys.len();
    }

    /// Yield all keys bound since the last call.
    ///
    /// This does not affect [`Self::pending_wake`].
    pub(in crate::solve) fn drain(&mut self) -> &[K] {
        let start = std::mem::replace(&mut self.drain_cursor, self.keys.len());
        &self.keys[start..]
    }
}
