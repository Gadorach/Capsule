use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{SaveNumber, SavedData};
use crate::board::Shared;

/// The saves of the player, one of which is played with, every copy being the same data.
#[derive(Debug, Clone)]
pub struct PlayerSaves(Shared<NumberedSaves>);

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NumberedSaves {
    /// Always has the one that is played with.
    saves: BTreeMap<SaveNumber, SavedData>,
    chosen: SaveNumber,
    /// The names of the parts that are used in the place of others, which stay as they are meanwhile.
    stand_ins: BTreeMap<String, String>,
}

impl PlayerSaves {
    /// Plays with one of some saves, which is empty when it is not among them.
    #[must_use]
    pub fn new(mut saves: BTreeMap<SaveNumber, SavedData>, chosen: SaveNumber) -> Self {
        saves.entry(chosen).or_default();
        Self(Shared::new(NumberedSaves {
            saves,
            chosen,
            stand_ins: BTreeMap::new(),
        }))
    }

    /// The save that is played with.
    #[must_use]
    pub fn chosen(&self) -> SavedData {
        let saves = self.0.lock();
        saves.saves.get(&saves.chosen).cloned().unwrap_or_default()
    }

    /// Which one is played with.
    #[must_use]
    pub fn number(&self) -> SaveNumber {
        self.0.lock().chosen
    }

    /// One of the saves, if it exists.
    #[must_use]
    pub fn numbered(&self, number: SaveNumber) -> Option<SavedData> {
        self.0.lock().saves.get(&number).cloned()
    }

    /// Plays with another save from now on, which is empty when it did not exist.
    pub fn choose(&self, number: SaveNumber) {
        let mut saves = self.0.lock();
        saves.saves.entry(number).or_default();
        saves.chosen = number;
    }

    /// Uses another part under a name from now on, in every save.
    pub fn replace_part(&self, name: String, other: String) {
        self.0.lock().stand_ins.insert(name, other);
    }

    /// Uses every part under its own name again.
    pub fn use_own_parts(&self) {
        self.0.lock().stand_ins.clear();
    }

    /// The name of the part that is used under a name.
    #[must_use]
    pub fn used_part(&self, name: &str) -> String {
        let numbered = self.0.lock();
        numbered
            .stand_ins
            .get(name)
            .map_or(name, String::as_str)
            .to_owned()
    }

    /// The same saves, which can change without changing these.
    #[must_use]
    pub fn apart(&self) -> Self {
        let numbered = self.0.lock();
        let saves = numbered.saves.iter();
        let saves = saves.map(|(number, saved)| (*number, saved.apart()));
        let apart = Self::new(saves.collect(), numbered.chosen);
        apart.0.lock().stand_ins.clone_from(&numbered.stand_ins);
        apart
    }
}

impl Serialize for PlayerSaves {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.lock().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PlayerSaves {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut saves = NumberedSaves::deserialize(deserializer)?;
        saves.saves.entry(saves.chosen).or_default();
        Ok(Self(Shared::new(saves)))
    }
}

impl Default for PlayerSaves {
    fn default() -> Self {
        SavedData::default().into()
    }
}

impl From<SavedData> for PlayerSaves {
    fn from(saved: SavedData) -> Self {
        Self::new([(SaveNumber::FIRST, saved)].into(), SaveNumber::FIRST)
    }
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::*;

    fn money(saved: &SavedData) -> Option<INT> {
        saved.get("money").and_then(|money| money.as_int().ok())
    }

    #[test]
    fn another_save_is_played_with_without_changing_the_first_one() {
        let first = SavedData::default();
        first.set("money".to_owned(), INT::from(3).into());
        let saves = PlayerSaves::from(first);
        let copy = saves.clone();
        let second = SaveNumber::try_from(2).unwrap();
        assert!(saves.numbered(second).is_none());
        copy.choose(second);
        assert_eq!(saves.number(), second);
        assert_eq!(money(&saves.chosen()), None);
        saves.chosen().set("money".to_owned(), INT::from(5).into());
        copy.choose(SaveNumber::FIRST);
        assert_eq!(money(&saves.chosen()), Some(3));
        assert_eq!(money(&saves.numbered(second).unwrap()), Some(5));
    }

    #[test]
    fn the_saves_apart_have_their_own_data() {
        let first = SavedData::default();
        first.set("money".to_owned(), INT::from(3).into());
        let saves = PlayerSaves::from(first);
        let copy = saves.apart();
        assert_eq!(money(&copy.chosen()), Some(3));
        copy.chosen().set("money".to_owned(), INT::from(5).into());
        copy.choose(SaveNumber::try_from(2).unwrap());
        assert_eq!(money(&saves.chosen()), Some(3));
        assert_eq!(saves.number(), SaveNumber::FIRST);
    }

    #[test]
    fn a_save_that_is_missing_starts_empty() {
        let saves = PlayerSaves::new(BTreeMap::new(), SaveNumber::FIRST);
        saves.chosen().set("money".to_owned(), INT::from(3).into());
        assert_eq!(money(&saves.chosen()), Some(3));
    }

    #[test]
    fn a_part_stands_for_another_until_each_has_its_own_name() {
        let saves = PlayerSaves::default();
        saves.replace_part("campaign".to_owned(), "other_campaign".to_owned());
        assert_eq!(saves.used_part("campaign"), "other_campaign");
        assert_eq!(saves.used_part("options"), "options");
        assert_eq!(saves.apart().used_part("campaign"), "other_campaign");
        saves.use_own_parts();
        assert_eq!(saves.used_part("campaign"), "campaign");
    }
}
