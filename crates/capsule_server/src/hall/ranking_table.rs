use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use capsule_network::account::PublicKey;
use capsule_network::service::Standing;

use crate::store::StoredAccount;

/// The players who have fought, in the order of the ranking.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RankingTable {
    places: BTreeSet<(Reverse<i32>, PublicKey)>,
    points: BTreeMap<PublicKey, i32>,
}

impl RankingTable {
    /// Gives a player the place of what they have, or none as long as they have not fought.
    pub fn place(&mut self, account: &StoredAccount) {
        self.forget(&account.key);
        if account.has_fought() {
            self.places.insert((Reverse(account.points), account.key));
            self.points.insert(account.key, account.points);
        }
    }

    /// Takes a player out.
    pub fn forget(&mut self, player: &PublicKey) {
        if let Some(points) = self.points.remove(player) {
            self.places.remove(&(Reverse(points), *player));
        }
    }

    /// The best players.
    pub fn best(&self, count: usize) -> impl Iterator<Item = &PublicKey> {
        self.places.iter().take(count).map(|(_, player)| player)
    }

    /// What a player has done, those who have as many points sharing the same place.
    #[must_use]
    pub fn standing(&self, account: &StoredAccount) -> Standing {
        let is_better = |(points, _): &&(Reverse<i32>, PublicKey)| points.0 > account.points;
        let rank = self
            .points
            .contains_key(&account.key)
            .then(|| self.places.iter().take_while(is_better).count() + 1);
        Standing {
            rank: rank.and_then(|rank| u32::try_from(rank).ok()),
            points: account.points,
            wins: account.wins,
            losses: account.losses,
            draws: account.draws,
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_network::friend::FriendBook;

    use super::*;

    fn account(key: u8, points: i32, wins: u32) -> StoredAccount {
        let name = format!("Player {key}").parse().expect("a name");
        let key = PublicKey::new([key; PublicKey::BYTES]);
        StoredAccount {
            wins,
            ..StoredAccount::new(key, name, FriendBook::default(), points, 0)
        }
    }

    #[test]
    fn the_players_are_in_the_order_of_their_points() {
        let mut table = RankingTable::default();
        let mut players = [
            account(1, 900, 1),
            account(2, 1100, 1),
            account(3, 1100, 2),
            account(4, 1000, 0),
        ];
        players.iter().for_each(|player| table.place(player));
        let rank = |table: &RankingTable, player: &StoredAccount| table.standing(player).rank;
        assert_eq!(rank(&table, &players[1]), Some(1));
        assert_eq!(rank(&table, &players[2]), Some(1));
        assert_eq!(rank(&table, &players[0]), Some(3));
        // This one has not fought.
        assert_eq!(rank(&table, &players[3]), None);
        players[0].points = 1200;
        table.place(&players[0]);
        assert_eq!(
            table.best(2).collect::<Vec<_>>(),
            [&players[0].key, &players[1].key]
        );
        table.forget(&players[0].key);
        assert_eq!(table.best(9).count(), 2);
    }
}
