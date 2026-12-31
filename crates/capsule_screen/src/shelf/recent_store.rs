use std::fmt;
use std::hash::{Hash, RandomState};
use std::num::NonZeroUsize;
use std::sync::Arc;

use clru::{CLruCache, WeightScale};

use crate::board::Shared;

/// Things that take long to make, the ones used least recently being forgotten once all of them take too much memory.
///
/// Those that are forgotten while something shows them stay there until it does not.
pub struct RecentStore<K, V> {
    kept: Shared<CLruCache<K, Measured<V>, RandomState, OwnSize>>,
}

/// A thing and the memory it takes, in bytes.
struct Measured<V> {
    thing: Arc<V>,
    size: usize,
}

/// Counts each thing for the memory it takes.
struct OwnSize;

impl<K, V> WeightScale<K, Measured<V>> for OwnSize {
    fn weight(&self, _: &K, kept: &Measured<V>) -> usize {
        kept.size
    }
}

impl<K: Eq + Hash, V> RecentStore<K, V> {
    /// Nothing yet, with the memory all the things may take, in bytes.
    #[must_use]
    pub fn new(size: NonZeroUsize) -> Self {
        Self {
            kept: Shared::new(CLruCache::with_scale(size, OwnSize)),
        }
    }

    /// Something that is still there.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<Arc<V>> {
        self.kept.lock().get(key).map(|kept| Arc::clone(&kept.thing))
    }

    /// Keeps something that takes `size` bytes, unless the same has been kept meanwhile, and gives the one to use.
    ///
    /// What is larger than the whole store is not kept.
    pub fn keep(&self, key: K, thing: V, size: usize) -> Arc<V> {
        let mut store = self.kept.lock();
        if let Some(kept) = store.get(&key) {
            return Arc::clone(&kept.thing);
        }
        let thing = Arc::new(thing);
        let measured = Measured {
            thing: Arc::clone(&thing),
            size,
        };
        drop(store.put_with_weight(key, measured));
        thing
    }

    /// Forgets the things that are not as they were any more, and gives them.
    #[must_use]
    pub fn take(&self, is_old: impl Fn(&K) -> bool) -> Vec<(K, Arc<V>)>
    where
        K: Clone,
    {
        let mut old = Vec::new();
        self.kept.lock().retain(|key, kept| {
            let goes = is_old(key);
            if goes {
                old.push((key.clone(), Arc::clone(&kept.thing)));
            }
            !goes
        });
        old
    }

    /// Forgets the things that are not as they were any more.
    pub fn forget(&self, is_old: impl Fn(&K) -> bool) {
        self.kept.lock().retain(|key, _| !is_old(key));
    }
}

impl<K, V> Clone for RecentStore<K, V> {
    fn clone(&self) -> Self {
        Self {
            kept: self.kept.clone(),
        }
    }
}

impl<K: Eq + Hash, V> fmt::Debug for RecentStore<K, V> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let store = self.kept.lock();
        formatter
            .debug_struct("RecentStore")
            .field("count", &store.len())
            .field("size", &store.weight())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(size: usize) -> RecentStore<&'static str, u8> {
        RecentStore::new(NonZeroUsize::new(size).expect("a size"))
    }

    #[test]
    fn the_thing_used_least_recently_is_forgotten_first() {
        let store = store(100);
        store.keep("first", 1, 40);
        store.keep("second", 2, 40);
        assert_eq!(store.get(&"first").as_deref(), Some(&1));
        store.keep("third", 3, 40);
        assert_eq!(store.get(&"first").as_deref(), Some(&1));
        assert_eq!(store.get(&"second"), None);
        assert_eq!(store.get(&"third").as_deref(), Some(&3));
    }

    #[test]
    fn a_thing_that_has_changed_is_made_again() {
        let store = store(100);
        store.keep("first", 1, 40);
        store.keep("second", 2, 40);
        store.forget(|name| *name == "first");
        assert_eq!(store.get(&"first"), None);
        assert_eq!(*store.keep("first", 3, 40), 3);
        assert_eq!(store.get(&"second").as_deref(), Some(&2));
    }

    #[test]
    fn what_is_forgotten_is_given() {
        let store = store(100);
        let first = store.keep("first", 1, 40);
        store.keep("second", 2, 40);
        let old = store.take(|name| *name == "first");
        assert_eq!(old, [("first", first)]);
        assert_eq!(store.get(&"first"), None);
        assert_eq!(store.get(&"second").as_deref(), Some(&2));
    }

    #[test]
    fn a_large_thing_takes_the_place_of_several_small_ones() {
        let store = store(100);
        for name in ["first", "second", "third"] {
            store.keep(name, 0, 30);
        }
        store.keep("large", 1, 60);
        let there = ["first", "second", "third", "large"].map(|name| store.get(&name).is_some());
        assert_eq!(there, [false, false, true, true]);
    }

    #[test]
    fn what_is_larger_than_the_store_is_given_without_being_kept() {
        let store = store(100);
        store.keep("small", 1, 10);
        assert_eq!(*store.keep("huge", 2, 1000), 2);
        assert_eq!(store.get(&"huge"), None);
        assert_eq!(store.get(&"small").as_deref(), Some(&1));
    }

    #[test]
    fn the_same_thing_made_twice_at_once_is_kept_once() {
        let store = store(100);
        let kept = store.keep("name", 1, 10);
        let given = store.keep("name", 2, 10);
        assert!(Arc::ptr_eq(&kept, &given));
    }

    #[test]
    fn the_copies_of_a_store_have_the_same_things() {
        let store = store(100);
        store.clone().keep("name", 1, 10);
        assert_eq!(store.get(&"name").as_deref(), Some(&1));
    }
}
