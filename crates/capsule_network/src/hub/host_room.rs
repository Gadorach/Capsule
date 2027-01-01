use std::collections::BTreeMap;
use std::time::Duration;

use super::PeerFault;
use super::given_ticks::REPEAT_TIME;
use super::room_member::RoomMember;
use crate::account::{PlayerName, PublicKey};
use crate::exchange::{InputBook, InputRun, RunRequest};
use crate::message::{GamePast, GuestUpdate, HostMessage, HostUpdate, PeerUpdate, SharedData, StateDigest};
use crate::room::{GameNumber, RoomPlace, RoomPlayer};

mod latecomers;

#[cfg(all(test, feature = "transport"))]
mod tests;

/// Time after which a computer hears from the one that keeps the party even when there is nothing new.
const LIVELY_TIME: Duration = Duration::from_millis(250);
/// Time between two updates of a computer for each of the others, what comes from everybody at about the same time being told at once.
///
/// A larger party does not make the computer that keeps it send more packets in a second.
const GATHERING_TIME: Duration = Duration::from_millis(1);

/// Computers that play together, or that are about to.
#[derive(Debug)]
pub struct HostRoom {
    game: GameNumber,
    /// When it was made.
    pub opened_at: Duration,
    /// Whether its computers play.
    pub is_started: bool,
    members: BTreeMap<RoomPlace, RoomMember>,
    /// Where somebody who comes late takes the game up, or nothing when nobody can.
    past: Option<GamePast>,
    /// The last tick that somebody has told the game can be taken up from, whether anybody can.
    past_tick: Option<u32>,
    /// How many times somebody has come into the game.
    entrances: u32,
    /// Those who want to come into the game and have no place yet.
    awaiting: Vec<(PublicKey, PlayerName)>,
}

/// A message, and who it is for.
pub type Letter = (PublicKey, HostMessage);

impl HostRoom {
    /// Gathers some computers for a game.
    pub fn open(
        game: GameNumber,
        players: impl IntoIterator<Item = (PublicKey, RoomPlayer)>,
        opened_at: Duration,
        letters: &mut Vec<Letter>,
    ) -> Self {
        let members = players.into_iter().map(|(id, player)| {
            let place = player.place;
            (place, RoomMember::new(id, player))
        });
        let members: BTreeMap<_, _> = members.collect();
        let players: Vec<_> = members.values().map(|member| member.player.clone()).collect();
        letters.extend(members.iter().filter_map(|(place, member)| {
            let gathering = HostMessage::Gathering {
                game,
                place: *place,
                players: players.clone(),
            };
            Some((member.player_id?, gathering))
        }));
        Self {
            game,
            opened_at,
            is_started: false,
            members,
            past: None,
            past_tick: None,
            entrances: 0,
            awaiting: Vec::new(),
        }
    }

    /// What tells the game from the others of the party.
    pub const fn number(&self) -> GameNumber {
        self.game
    }

    /// Tells something to everybody but one.
    fn tell_others(&self, place: RoomPlace, message: &HostMessage, letters: &mut Vec<Letter>) {
        let others = self.members.values();
        let others = others.filter(|member| member.player.place != place && member.hears());
        letters.extend(others.filter_map(|member| Some((member.player_id?, message.clone()))));
    }

    /// Lets a computer out, and tells whether the room goes on without it, which it only does once everybody plays.
    pub fn leave(&mut self, place: RoomPlace, letters: &mut Vec<Letter>) -> bool {
        if !self.is_started {
            self.tell_others(place, &HostMessage::Cancelled, letters);
            return false;
        }
        let Some(member) = self.members.get_mut(&place) else {
            return true;
        };
        if member.arrival.is_some() {
            self.members.remove(&place);
            return true;
        }
        member.player_id = None;
        let ticks = member.book.count();
        if self.members.values().any(RoomMember::plays) {
            self.tell_others(place, &HostMessage::Left { place, ticks }, letters);
            return true;
        }
        // There is nobody left to play with for those who were coming.
        self.cancel(letters);
        false
    }

    /// Tells everybody that nobody plays.
    pub fn cancel(&self, letters: &mut Vec<Letter>) {
        letters.extend(self.players().map(|id| (id, HostMessage::Cancelled)));
    }

    /// Everybody who is there.
    pub fn players(&self) -> impl Iterator<Item = PublicKey> {
        self.members.values().filter_map(|member| member.player_id)
    }

    /// Passes to the others what a computer gives them, which it does once.
    ///
    /// # Errors
    /// Fails when it is not the time for it.
    pub fn bring(
        &mut self,
        place: RoomPlace,
        data: SharedData,
        letters: &mut Vec<Letter>,
    ) -> Result<(), PeerFault> {
        let member = self.members.get_mut(&place).ok_or(PeerFault::OutOfPlace)?;
        if (self.is_started && member.arrival.is_none()) || member.data.is_some() {
            return Err(PeerFault::OutOfPlace);
        }
        member.data = Some(data.clone());
        self.tell_others(place, &HostMessage::Brought { place, data }, letters);
        Ok(())
    }

    /// Starts as soon as everybody has given what the others need, `trip` being the longest way from one computer to another.
    pub fn follow_start(&mut self, trip: Duration, letters: &mut Vec<Letter>) {
        if self.is_started || self.members.values().any(|member| member.data.is_none()) {
            return;
        }
        self.is_started = true;
        letters.extend(self.players().map(|id| (id, HostMessage::Starting { trip })));
        // It takes room, and nobody needs it any more.
        for member in self.members.values_mut() {
            member.data = None;
        }
    }

    /// Compares the state of the game of a computer with the others.
    ///
    /// Everybody compares theirs with the first one who is there, who compares it with everybody.
    ///
    /// # Errors
    /// Fails when nobody plays yet.
    pub fn compare(
        &self,
        place: RoomPlace,
        state: StateDigest,
        letters: &mut Vec<Letter>,
    ) -> Result<(), PeerFault> {
        if !self.is_started {
            return Err(PeerFault::OutOfPlace);
        }
        let compared = HostMessage::Compared { place, state };
        let first = self.members.values().find(|member| member.plays());
        match first {
            Some(first) if first.player.place != place => {
                letters.extend(first.player_id.map(|id| (id, compared)));
            }
            _ => self.tell_others(place, &compared, letters),
        }
        Ok(())
    }

    /// Takes what a computer plays.
    ///
    /// # Errors
    /// Fails when it does not wait for the others.
    pub fn receive(&mut self, place: RoomPlace, update: GuestUpdate) -> Result<(), PeerFault> {
        let is_started = self.is_started;
        let entrances = self.entrances;
        let Some(member) = self.members.get_mut(&place) else {
            return Err(PeerFault::OutOfPlace);
        };
        let plays = is_started && member.arrival.is_none();
        if !plays && !update.own.is_empty() {
            return Err(PeerFault::OutOfPlace);
        }
        // What was said before somebody came may be about who had their place.
        if update.entrances == entrances {
            for (given, heard) in member.given.iter_mut().zip(update.heard) {
                given.hear(heard);
            }
        }
        let is_new = !member.book.receive(update.own.into_ticks()).is_empty();
        if is_new {
            let others = self.members.values_mut();
            for other in others.filter(|other| other.player.place != place) {
                other.is_behind = true;
            }
        }
        self.check_lead(place)?;
        self.forget();
        Ok(())
    }

    /// Checks that a computer waits for those who play.
    fn check_lead(&self, place: RoomPlace) -> Result<(), PeerFault> {
        let Some(member) = self.members.get(&place) else {
            return Ok(());
        };
        let others = self.members.values();
        let others = others.filter(|other| other.player.place != place && other.plays());
        match others.map(|other| other.heard(place)).min() {
            Some(heard) => Ok(member.book.check_lead(heard)?),
            None => Ok(()),
        }
    }

    /// Forgets what everybody has and what nobody who comes late needs.
    fn forget(&mut self) {
        self.close_when_too_long();
        for place in self.members.keys().copied().collect::<Vec<_>>() {
            let others = self.members.values();
            let others = others.filter(|other| other.player.place != place && other.hears());
            let heard = others.map(|other| other.heard(place));
            // Those who come late play everything again since the last time the game could be taken up.
            let past = self.past.as_ref();
            let past = past.map(|past| past.places.get(&place).map_or(0, |past| past.given));
            let needed = heard.chain(past).min().unwrap_or(u32::MAX);
            if let Some(member) = self.members.get_mut(&place) {
                // The game may still tell that those who come late take it up a little before.
                let recent = member.book.count().saturating_sub(InputBook::LONGEST_LEAD);
                member.book.forget_before(needed.min(recent));
            }
        }
    }

    /// What a computer is to be told of what the others play.
    fn told_to(&self, member: &RoomMember) -> BTreeMap<RoomPlace, InputRun> {
        let place = member.player.place;
        let others = self.members.iter().filter(|(other, _)| **other != place);
        let count = others.clone().filter(|(_, other)| other.plays()).count();
        let [light, room] = [PeerUpdate::LIGHT, PeerUpdate::ROOM].map(|room| PeerUpdate::share(room, count));
        let runs = others.map(|(other, theirs)| {
            let given = member.given[other.index()];
            let run = theirs.book.run(RunRequest {
                heard: given.heard(),
                sent: given.sent(),
                light,
                room,
            });
            (*other, run)
        });
        runs.filter(|(_, run)| !run.is_empty()).collect()
    }

    /// What the computers are to be told of what the others play.
    pub fn updates(&mut self, now: Duration) -> Vec<(PublicKey, HostUpdate)> {
        if !self.is_started {
            return Vec::new();
        }
        let mut updates = Vec::new();
        let count = self.members.values().filter(|member| member.plays()).count();
        let others = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
        for place in self.members.keys().copied().collect::<Vec<_>>() {
            let Some(member) = self.members.get_mut(&place).filter(|member| member.hears()) else {
                continue;
            };
            let Some(id) = member.player_id else {
                continue;
            };
            member.given.iter_mut().for_each(|given| given.follow(now));
            let since = now.saturating_sub(member.told_at);
            let is_new = member.is_behind && since >= GATHERING_TIME * others;
            let member = &self.members[&place];
            let is_due = is_new || since >= LIVELY_TIME || (since >= REPEAT_TIME && self.misses(member));
            if !is_due {
                continue;
            }
            let others = self.told_to(member);
            let ends: Vec<_> = others.iter().map(|(other, run)| (*other, run.end())).collect();
            let update = HostUpdate {
                game: self.game,
                entrances: self.entrances,
                heard: member.book.count(),
                others,
            };
            updates.push((id, update));
            if let Some(member) = self.members.get_mut(&place) {
                (member.is_behind, member.told_at) = (false, now);
                for (other, end) in ends {
                    member.given[other.index()].send(end);
                }
            }
        }
        updates
    }

    /// Whether a computer has not said that it had everything the others play.
    fn misses(&self, member: &RoomMember) -> bool {
        let mut others = self.members.iter();
        others
            .any(|(place, other)| *place != member.player.place && other.book.count() > member.heard(*place))
    }
}
