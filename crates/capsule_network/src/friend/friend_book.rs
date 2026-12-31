use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{FriendEntry, FriendTie, PartedPlayer};
use crate::account::{PlayerName, PublicKey};

/// Everybody whom the computer of a player remembers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "WrittenBook", into = "WrittenBook")]
pub struct FriendBook {
    friends: BTreeMap<PublicKey, FriendEntry>,
    /// Those who are no friends any more, and whether they know it.
    parted: BTreeMap<PublicKey, bool>,
}

/// A book as it is written.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct WrittenBook {
    friends: Vec<FriendEntry>,
    parted: Vec<PartedPlayer>,
}

impl FriendBook {
    /// Most players in the list of a player, those who have not answered yet too.
    pub const LONGEST: usize = 100;
    /// Most players who are remembered not to be friends any more.
    const LONGEST_PARTED: usize = 1000;

    /// Everybody in the list of the player.
    pub fn friends(&self) -> impl Iterator<Item = &FriendEntry> {
        self.friends.values()
    }

    /// Whether nobody else can be in the list.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.friends.len() >= Self::LONGEST
    }

    /// Somebody in the list.
    #[must_use]
    pub fn friend(&self, key: &PublicKey) -> Option<&FriendEntry> {
        self.friends.get(key)
    }

    /// Whoever has a name in the list.
    #[must_use]
    pub fn named(&self, name: &PlayerName) -> Option<&FriendEntry> {
        let name = name.folded();
        self.friends().find(|friend| friend.name.folded() == name)
    }

    /// What another player is for the player.
    #[must_use]
    pub fn tie(&self, key: &PublicKey) -> Option<FriendTie> {
        self.friend(key).map(|friend| friend.tie)
    }

    /// Writes what another player is for the player.
    pub fn write(&mut self, friend: FriendEntry) {
        self.parted.remove(&friend.key);
        self.friends.insert(friend.key, friend);
    }

    /// Takes another player out of the list because they do not want to be there.
    pub fn forget(&mut self, key: &PublicKey) -> Option<FriendEntry> {
        self.friends.remove(key)
    }

    /// Takes another player out of the list because the player does not want them there.
    pub fn part(&mut self, parted: PartedPlayer) {
        self.friends.remove(&parted.key);
        self.parted.insert(parted.key, parted.is_told);
        while self.parted.len() > Self::LONGEST_PARTED {
            self.parted.pop_first();
        }
    }

    /// Whether another player knows that they are no friend any more, or nothing when they have never been one.
    #[must_use]
    pub fn parting(&self, key: &PublicKey) -> Option<bool> {
        self.parted.get(key).copied()
    }
}

impl From<WrittenBook> for FriendBook {
    fn from(written: WrittenBook) -> Self {
        let friends = written.friends.into_iter();
        let parted = written.parted.into_iter();
        Self {
            friends: friends.map(|friend| (friend.key, friend)).collect(),
            parted: parted.map(|parted| (parted.key, parted.is_told)).collect(),
        }
    }
}

impl From<FriendBook> for WrittenBook {
    fn from(book: FriendBook) -> Self {
        let parted = book.parted.into_iter();
        Self {
            friends: book.friends.into_values().collect(),
            parted: parted
                .map(|(key, is_told)| PartedPlayer { key, is_told })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, key: u8) -> FriendEntry {
        FriendEntry {
            name: name.parse().expect("a name"),
            key: PublicKey::new([key; PublicKey::BYTES]),
            tie: FriendTie::Friend,
            vow: None,
        }
    }

    #[test]
    fn somebody_is_a_friend_or_is_not_any_more() {
        let mut book = FriendBook::default();
        let mana = entry("Mana", 1);
        book.write(mana.clone());
        assert_eq!(book.named(&"MANA".parse().expect("a name")), Some(&mana));
        assert_eq!(book.tie(&mana.key), Some(FriendTie::Friend));
        assert_eq!(book.parting(&mana.key), None);
        book.part(PartedPlayer {
            key: mana.key,
            is_told: false,
        });
        assert_eq!(book.tie(&mana.key), None);
        assert_eq!(book.parting(&mana.key), Some(false));
        book.write(mana.clone());
        assert_eq!(book.parting(&mana.key), None);
        assert_eq!(book.forget(&mana.key), Some(mana));
        assert_eq!(book, FriendBook::default());
    }

    #[test]
    fn those_who_are_no_friends_do_not_fill_the_computer() {
        let mut book = FriendBook::default();
        for number in 0..FriendBook::LONGEST_PARTED + 5 {
            let mut key = [0; PublicKey::BYTES];
            key[..8].copy_from_slice(&number.to_be_bytes());
            let key = PublicKey::new(key);
            book.part(PartedPlayer { key, is_told: true });
        }
        assert_eq!(book.parted.len(), FriendBook::LONGEST_PARTED);
    }
}
