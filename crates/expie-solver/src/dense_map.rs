//! Map from dense variable keys to values.

use std::marker::PhantomData;

use crate::DenseKey;

/// A map from [`DenseKey`]s to values.
// PERF: Each key has a unique index, so the values are kept in a list and looked
// up by index. This avoids hashing the key. Unused indices below the highest
// used index still take up space.
#[derive(Debug, Clone)]
pub struct DenseMap<K, V> {
    /// The value of each key, by [`DenseKey::index`].
    values: Vec<V>,
    /// Prevents access using a different type of key, which would assign other
    /// meanings to the same indices.
    key: PhantomData<K>,
}

/// Unlike the derived implementation, does not require `K` and `V` to implement
/// [`Default`].
impl<K, V> Default for DenseMap<K, V> {
    fn default() -> Self {
        Self {
            values: Vec::new(),
            key: PhantomData,
        }
    }
}

impl<K: DenseKey, V> DenseMap<K, V> {
    /// Get the value of `key`.
    ///
    /// Returns [`None`] if neither `key` nor any key with a higher index was
    /// passed to [`Self::get_mut_or_default`]. Otherwise, a key that was never
    /// passed to that method has the default value.
    #[must_use = "getter"]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.values.get(key.index())
    }

    /// Get the value of `key` for modification.
    ///
    /// Returns [`None`] in the same cases as [`Self::get`].
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.values.get_mut(key.index())
    }

    /// Get the value of `key` for modification. If `key` has no value yet, the
    /// value is set to the default value first.
    pub fn get_mut_or_default(&mut self, key: &K) -> &mut V
    where
        V: Default,
    {
        let index = key.index();
        // The value is accessed by its position, so the list has to contain an
        // entry for `index` and for all lower indices.
        if index >= self.values.len() {
            self.values.resize_with(index + 1, V::default);
        }
        &mut self.values[index]
    }
}

#[cfg(test)]
mod tests {
    use super::DenseMap;

    /// Accessing a key for modification also adds default values for all keys
    /// with a lower index, but not for keys with a higher index.
    #[test]
    fn grows_up_to_modified_key() {
        let mut map = DenseMap::<usize, i32>::default();
        assert_eq!(map.get(&0), None);
        *map.get_mut_or_default(&2) = 5;
        assert_eq!(
            [0, 1, 2, 3].map(|key| map.get(&key).copied()),
            [Some(0), Some(0), Some(5), None]
        );
        *map.get_mut_or_default(&2) += 1;
        assert_eq!(map.get(&2), Some(&6));
    }
}
