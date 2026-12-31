use serde::{Deserialize, Serialize};

use super::{PlayerSaves, SaveSlot, SavedData};

/// What each of the saves holds, every copy being the same data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedSlots {
    /// What the player keeps, in several saves.
    pub player: PlayerSaves,
    /// What somebody who comes to trade or to play keeps, which is empty until then.
    pub guest: SavedData,
    /// What the others who have come to play keep.
    pub others: Vec<SavedData>,
}

impl SavedSlots {
    /// The same data, which can change without changing this one.
    #[must_use]
    pub fn apart(&self) -> Self {
        Self {
            player: self.player.apart(),
            guest: self.guest.apart(),
            others: self.others.iter().map(SavedData::apart).collect(),
        }
    }

    /// Every save that is there, the one of the player first.
    pub fn slots(&self) -> impl Iterator<Item = SaveSlot> {
        let others = (0..self.others.len()).map(SaveSlot::Other);
        SaveSlot::USUAL.into_iter().chain(others)
    }

    /// The data of a save, which is empty when nobody has brought it.
    #[must_use]
    pub fn slot(&self, slot: SaveSlot) -> SavedData {
        match slot {
            SaveSlot::Player => self.player.chosen(),
            SaveSlot::Guest => self.guest.clone(),
            SaveSlot::Other(number) => self.others.get(number).cloned().unwrap_or_default(),
        }
    }

    /// The name of the part that is used under a name in a save. Only the player can have others.
    #[must_use]
    pub fn used_part(&self, slot: SaveSlot, name: &str) -> String {
        match slot {
            SaveSlot::Player => self.player.used_part(name),
            SaveSlot::Guest | SaveSlot::Other(_) => name.to_owned(),
        }
    }
}

impl From<SavedData> for SavedSlots {
    fn from(player: SavedData) -> Self {
        Self {
            player: player.into(),
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::*;

    #[test]
    fn each_save_has_its_own_data() {
        let slots = SavedSlots::from(SavedData::default());
        slots
            .slot(SaveSlot::Guest)
            .set("money".to_owned(), INT::from(3).into());
        assert!(slots.player.chosen().get("money").is_none());
        assert!(slots.guest.get("money").is_some());
    }

    #[test]
    fn those_who_come_to_play_have_their_own_saves() {
        let slots = SavedSlots {
            others: vec![SavedData::default(), SavedData::default()],
            ..SavedSlots::default()
        };
        let expected = [
            SaveSlot::Player,
            SaveSlot::Guest,
            SaveSlot::Other(0),
            SaveSlot::Other(1),
        ];
        assert!(slots.slots().eq(expected));
        slots.others[1].set("money".to_owned(), INT::from(3).into());
        assert!(slots.slot(SaveSlot::Other(1)).get("money").is_some());
        assert!(slots.apart().slot(SaveSlot::Other(1)).get("money").is_some());
        assert!(slots.slot(SaveSlot::Other(2)).get("money").is_none());
    }

    #[test]
    fn data_set_apart_changes_alone() {
        let slots = SavedSlots::from(SavedData::default());
        let money = |slots: &SavedSlots| {
            slots
                .player
                .chosen()
                .get("money")
                .and_then(|money| money.as_int().ok())
        };
        slots.player.chosen().set("money".to_owned(), INT::from(3).into());
        let apart = slots.apart();
        assert_eq!(money(&apart), Some(3));
        apart.player.chosen().set("money".to_owned(), INT::from(5).into());
        assert_eq!((money(&slots), money(&apart)), (Some(3), Some(5)));
    }
}
