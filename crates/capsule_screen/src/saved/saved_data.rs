use std::collections::BTreeMap;

use rhai::{Dynamic, Map};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::board::Shared;

/// What the player keeps, every copy being the same data.
///
/// The scripts of the screens choose what is in it.
#[derive(Debug, Clone, Default)]
pub struct SavedData(Shared<BTreeMap<String, Dynamic>>);

impl SavedData {
    /// A copy of the part kept under a name, or nothing.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Dynamic> {
        self.0.lock().get(name).cloned()
    }

    /// Replaces the part kept under a name.
    pub fn set(&self, name: String, part: Dynamic) {
        self.0.lock().insert(name, part);
    }

    /// A copy of everything that is kept, by name.
    #[must_use]
    pub fn parts(&self) -> Map {
        let parts = self.0.lock();
        let parts = parts.iter();
        parts
            .map(|(name, part)| (name.into(), part.flatten_clone()))
            .collect()
    }

    /// Has what other data have from now on, and nothing else.
    pub fn replace(&self, other: &Self) {
        let parts = std::mem::take(&mut *other.apart().0.lock());
        *self.0.lock() = parts;
    }

    /// The same data, which can change without changing this one.
    #[must_use]
    pub fn apart(&self) -> Self {
        let parts = self.0.lock();
        let parts = parts
            .iter()
            .map(|(name, part)| (name.clone(), part.flatten_clone()));
        Self(Shared::new(parts.collect()))
    }
}

impl Serialize for SavedData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.lock().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SavedData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        BTreeMap::deserialize(deserializer).map(|parts| Self(Shared::new(parts)))
    }
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::*;

    #[test]
    fn copies_share_their_data() {
        let saved = SavedData::default();
        let copy = saved.clone();
        copy.set("money".to_owned(), INT::from(3).into());
        let money = saved.get("money").and_then(|money| money.as_int().ok());
        assert_eq!(money, Some(3));
        assert!(saved.get("story").is_none());
    }

    #[test]
    fn replaced_data_stay_apart() {
        let (saved, other) = (SavedData::default(), SavedData::default());
        saved.set("story".to_owned(), INT::from(1).into());
        other.set("money".to_owned(), INT::from(3).into());
        let copy = saved.clone();
        saved.replace(&other);
        other.set("money".to_owned(), INT::from(5).into());
        let money = copy.get("money").and_then(|money| money.as_int().ok());
        assert_eq!(money, Some(3));
        assert!(copy.get("story").is_none());
        assert_eq!(copy.parts().len(), 1);
        saved.replace(&copy);
        assert!(saved.get("money").is_some());
    }
}
