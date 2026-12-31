use std::iter;

use capsule_network::account::PublicKey;
use serde::{Deserialize, Serialize};

use super::{MatchPlace, Pairing};

/// Players of a match.
const SIDES: usize = 2;

/// Who meets whom in a tournament, those who lose going out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bracket {
    /// The matches of each round, the last round having a single one.
    rounds: Vec<Vec<Pairing>>,
}

impl Bracket {
    /// The bracket of some players, the best one coming first.
    ///
    /// The best ones meet as late as possible, and have nobody to meet in the first round when there are places left.
    #[must_use]
    pub fn new(seeds: &[PublicKey]) -> Self {
        let size = seeds.len().next_power_of_two().max(SIDES);
        let places = seeded_places(size);
        let (pairs, _) = places.as_chunks::<SIDES>();
        let first = pairs.iter().map(|pair| Pairing {
            players: pair.map(|place| seeds.get(place).copied()),
            winner: None,
        });
        let mut rounds: Vec<Vec<_>> = vec![first.collect()];
        rounds.extend(
            iter::successors(Some(size / SIDES), |matches| Some(matches / SIDES))
                .skip(1)
                .take_while(|matches| *matches > 0)
                .map(|matches| vec![Pairing::default(); matches]),
        );
        let mut bracket = Self { rounds };
        for rank in 0..size / SIDES {
            let place = MatchPlace { round: 0, rank };
            if let [Some(_), None] = bracket.rounds[0][rank].players {
                bracket.settle(place, 0);
            }
        }
        bracket
    }

    /// The matches of each round.
    #[must_use]
    pub fn rounds(&self) -> &[Vec<Pairing>] {
        &self.rounds
    }

    /// A match.
    #[must_use]
    pub fn pairing(&self, place: MatchPlace) -> Option<&Pairing> {
        self.rounds.get(place.round)?.get(place.rank)
    }

    /// The matches whose two players are known and that nobody has won.
    pub fn open(&self) -> impl Iterator<Item = (MatchPlace, [PublicKey; SIDES])> {
        self.rounds.iter().enumerate().flat_map(|(round, matches)| {
            matches.iter().enumerate().filter_map(move |(rank, pairing)| {
                let ([Some(first), Some(second)], None) = (pairing.players, pairing.winner) else {
                    return None;
                };
                Some((MatchPlace { round, rank }, [first, second]))
            })
        })
    }

    /// How many players are left at the start of the round of a match.
    #[must_use]
    pub fn left(&self, place: MatchPlace) -> usize {
        self.rounds
            .get(place.round)
            .map_or(0, |matches| matches.len() * SIDES)
    }

    /// Lets one of the two players of a match go on.
    pub fn settle(&mut self, place: MatchPlace, winner: usize) {
        let pairing = self
            .rounds
            .get_mut(place.round)
            .and_then(|matches| matches.get_mut(place.rank));
        let Some(pairing) = pairing else {
            return;
        };
        pairing.winner = Some(winner);
        let player = pairing.players.get(winner).copied().flatten();
        let next = self.rounds.get_mut(place.round + 1);
        if let Some(next) = next.and_then(|matches| matches.get_mut(place.rank / SIDES)) {
            next.players[place.rank % SIDES] = player;
        }
    }

    /// Whoever has won the last match.
    #[must_use]
    pub fn champion(&self) -> Option<PublicKey> {
        let last = self.rounds.last()?.first()?;
        last.players.get(last.winner?).copied().flatten()
    }
}

/// The ranks of the players in the order of their places, the two best ones meeting in the last round only.
fn seeded_places(size: usize) -> Vec<usize> {
    let mut places = vec![0];
    while places.len() < size {
        let last = places.len() * SIDES - 1;
        places = places.into_iter().flat_map(|rank| [rank, last - rank]).collect();
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(count: u8) -> Vec<PublicKey> {
        (1..=count)
            .map(|key| PublicKey::new([key; PublicKey::BYTES]))
            .collect()
    }

    #[test]
    fn the_best_players_meet_last() {
        assert_eq!(seeded_places(8), [0, 7, 3, 4, 1, 6, 2, 5]);
        let players = players(4);
        let mut bracket = Bracket::new(&players);
        let open: Vec<_> = bracket.open().collect();
        assert_eq!(open.len(), 2);
        assert_eq!(open[0].1, [players[0], players[3]]);
        assert_eq!(open[1].1, [players[1], players[2]]);
        assert_eq!(bracket.left(open[0].0), 4);
        bracket.settle(open[0].0, 0);
        assert_eq!(bracket.open().count(), 1);
        bracket.settle(open[1].0, 1);
        let last: Vec<_> = bracket.open().collect();
        assert_eq!(
            last,
            [(MatchPlace { round: 1, rank: 0 }, [players[0], players[2]])]
        );
        assert_eq!(bracket.left(last[0].0), 2);
        assert_eq!(bracket.champion(), None);
        bracket.settle(last[0].0, 1);
        assert_eq!(bracket.champion(), Some(players[2]));
        assert_eq!(bracket.open().count(), 0);
    }

    #[test]
    fn every_number_of_players_has_a_champion() {
        for count in 2..=20 {
            let players = players(count);
            let mut bracket = Bracket::new(&players);
            let mut matches = 0;
            loop {
                let next = bracket.open().next();
                let Some((place, _)) = next else {
                    break;
                };
                // The best player of a match wins it.
                bracket.settle(place, 0);
                matches += 1;
            }
            assert_eq!(matches, usize::from(count) - 1, "{count}");
            assert_eq!(bracket.champion(), Some(players[0]), "{count}");
        }
    }
}
