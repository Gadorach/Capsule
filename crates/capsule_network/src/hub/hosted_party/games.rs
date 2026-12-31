use std::time::Duration;

use tracing::info;

use super::HostedParty;
use crate::account::PublicKey;
use crate::hub::PeerFault;
use crate::hub::host_room::{HostRoom, Letter};
use crate::message::{GuestUpdate, HostUpdate};
use crate::room::{GameNumber, RoomPlace, RoomPlayer};

/// Longest time the computers take to give what the others need before they play.
const GATHERING_TIME: Duration = Duration::from_secs(30);

impl HostedParty {
    /// Gathers the party for a game, when its first player asks for it and everybody waits to play.
    pub(super) fn start(&mut self, player: &PublicKey, now: Duration, letters: &mut Vec<Letter>) {
        if !self.is_first(player) || !self.state().is_ready() {
            return;
        }
        // A game only means something to those who know that they are in the party.
        self.tell_changes(letters);
        self.last_game = self.last_game.next();
        let game = self.last_game;
        let mut players = Vec::new();
        for (place, guest) in RoomPlace::all().zip(&mut self.guests) {
            guest.seat = Some((game, place));
            let name = guest.name.clone();
            players.push((guest.id, RoomPlayer { place, name }));
        }
        info!(players = players.len(), "the party plays");
        self.room = Some(HostRoom::open(game, players, now, letters));
        self.is_stale = true;
    }

    /// The room where somebody plays a game and their place there, unless they have left it since.
    pub(super) fn seat(
        &mut self,
        player: &PublicKey,
        game: GameNumber,
    ) -> Option<(&mut HostRoom, RoomPlace)> {
        let (own, place) = self.guest(player)?.seat?;
        let room = self.room.as_mut().filter(|_| own == game)?;
        Some((room, place))
    }

    /// Takes what somebody plays.
    ///
    /// # Errors
    /// Fails when they do not wait for the others.
    pub fn follow(&mut self, player: &PublicKey, update: GuestUpdate) -> Result<(), PeerFault> {
        match self.seat(player, update.game) {
            Some((room, place)) => room.receive(place, update),
            None => Ok(()),
        }
    }

    /// Takes somebody out of the game they play, if it is the one they name.
    pub fn leave_seat(&mut self, player: &PublicKey, named: Option<GameNumber>, letters: &mut Vec<Letter>) {
        let Some(guest) = self.guest(player) else {
            return;
        };
        let seat = guest
            .seat
            .filter(|(game, _)| named.is_none_or(|named| named == *game));
        let Some((_, place)) = seat else {
            return;
        };
        guest.seat = None;
        let goes_on = match &mut self.room {
            Some(room) => room.leave(place, letters),
            None => true,
        };
        if !goes_on {
            self.close_room();
        }
        self.is_stale = true;
    }

    /// Forgets a game that nobody plays any more.
    fn close_room(&mut self) {
        self.room = None;
        for guest in &mut self.guests {
            guest.seat = None;
        }
    }

    /// What those who play are to be told of what the others do, once those that take too long to be ready are not awaited any more.
    ///
    /// `round_trip` tells how long a message takes to go to a player and back.
    pub fn updates(
        &mut self,
        now: Duration,
        round_trip: impl Fn(&PublicKey) -> Option<Duration>,
        letters: &mut Vec<Letter>,
    ) -> Vec<(PublicKey, HostUpdate)> {
        let Some(room) = &mut self.room else {
            return Vec::new();
        };
        for (player, place) in room.seat_awaiting(letters) {
            if let Some(guest) = self.guests.iter_mut().find(|guest| guest.id == player) {
                guest.seat = Some((room.number(), place));
                self.is_stale = true;
            }
        }
        let trip = longest_trip(room.players().filter_map(|player| round_trip(&player)));
        room.follow_start(trip, letters);
        room.follow_arrivals(now, trip, letters);
        let is_late = !room.is_started && now.saturating_sub(room.opened_at) > GATHERING_TIME;
        if !is_late {
            return room.updates(now);
        }
        room.cancel(letters);
        self.close_room();
        self.is_stale = true;
        Vec::new()
    }
}

/// The longest way between two computers, from the time each takes to go to the one that keeps the party and back.
fn longest_trip(round_trips: impl Iterator<Item = Duration>) -> Duration {
    let mut round_trips: Vec<_> = round_trips.collect();
    round_trips.sort_unstable();
    round_trips.iter().rev().take(2).sum::<Duration>() / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_trip_is_between_the_two_that_are_the_furthest() {
        let trip = |milliseconds: &[u64]| {
            let trips = milliseconds.iter().copied().map(Duration::from_millis);
            longest_trip(trips)
        };
        assert_eq!(trip(&[]), Duration::ZERO);
        assert_eq!(trip(&[50]), Duration::from_millis(25));
        assert_eq!(trip(&[20, 60, 40]), Duration::from_millis(50));
    }
}
