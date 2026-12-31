use std::collections::VecDeque;
use std::time::Duration;

use tracing::{info, warn};

use super::{HostRoom, Letter};
use crate::account::{PlayerName, PublicKey};
use crate::exchange::InputFrame;
use crate::hub::PeerFault;
use crate::hub::arrival::Arrival;
use crate::hub::given_ticks::GivenTicks;
use crate::hub::room_member::RoomMember;
use crate::message::{GamePast, HostMessage, InputLog};
use crate::room::{RoomPlace, RoomPlayer};

/// Ticks between the moment the others learn that somebody comes and the first tick that waits for them, so that everybody has learnt it by then.
const NOTICE_TICKS: u32 = 30;
/// Most ticks that are kept for those who come late, after which nobody can until the game gives another moment to take it up from.
const LONGEST_PAST: u32 = 200_000;
/// Time between two parts of what the others have played, which leaves room for what they play meanwhile.
const LOG_REST: Duration = Duration::from_millis(20);

impl HostRoom {
    /// Whether somebody of the party can come into the game.
    pub fn is_open(&self) -> bool {
        let seats = self.past.as_ref().map(|past| past.seats);
        seats.is_some_and(|seats| self.players().count() < usize::from(seats))
    }

    /// Remembers where those who come late take the game up, as somebody who plays tells it.
    ///
    /// Once the one who tells it has left, the next one may tell what is already known.
    pub fn keep(&mut self, place: RoomPlace, past: GamePast) {
        let plays = self.members.get(&place).is_some_and(RoomMember::plays);
        let is_known = self.past_tick.is_some_and(|known| past.tick <= known);
        if !self.is_started || !plays || is_known || !self.reaches(&past) {
            return;
        }
        self.past_tick = Some(past.tick);
        for (place, member) in &mut self.members {
            if let Some(first) = past.first_tick(*place).filter(|_| member.arrival.is_none()) {
                member.first_tick = Some(first);
                // It is in what the game goes on from.
                member.data = None;
            }
        }
        self.past = Some(past).filter(|past| past.seats > 0);
        self.forget();
    }

    /// Whether everything that has been played since somewhere is still there.
    fn reaches(&self, past: &GamePast) -> bool {
        self.members.iter().all(|(place, member)| {
            let given = past.places.get(place).map_or(0, |past| past.given);
            !is_part(past, member) || member.book.keeps(given)
        })
    }

    /// Gives up the past when it takes too much room.
    pub(super) fn close_when_too_long(&mut self) {
        let mut members = self.members.values();
        if self.past.is_some() && members.any(|member| member.book.kept() > LONGEST_PAST) {
            self.past = None;
        }
    }

    /// Remembers that somebody wants to come into the game, or does not any more.
    pub fn ask(&mut self, id: PublicKey, name: &PlayerName, wants: bool) {
        self.forget_awaiting(&id);
        if wants && self.players().all(|player| player != id) {
            self.awaiting.push((id, name.clone()));
        }
    }

    /// Forgets that somebody wants to come into the game.
    pub fn forget_awaiting(&mut self, id: &PublicKey) {
        self.awaiting.retain(|(other, _)| other != id);
    }

    /// Gives a place to those who want to come and for whom there is one, and tells who has which.
    pub fn seat_awaiting(&mut self, letters: &mut Vec<Letter>) -> Vec<(PublicKey, RoomPlace)> {
        let mut seated = Vec::new();
        while self.is_open() && !self.awaiting.is_empty() {
            let Some(place) = self.free_place() else {
                break;
            };
            let (id, name) = self.awaiting.remove(0);
            let player = RoomPlayer { place, name };
            self.members.insert(place, RoomMember::late(id, player));
            let present = self.members.values().filter(|member| member.player_id.is_some());
            let gathering = HostMessage::Gathering {
                game: self.game,
                place,
                players: present.map(|member| member.player.clone()).collect(),
            };
            letters.push((id, gathering));
            seated.push((id, place));
        }
        seated
    }

    /// The first place that nobody has had since the game can be taken up.
    fn free_place(&self) -> Option<RoomPlace> {
        let past = self.past.as_ref()?;
        let is_told = |member: &RoomMember| {
            // Those who come may still be told what the one who has left has played.
            let mut others = self.members.values();
            is_part(past, member) || others.any(|other| other.arrival.is_some())
        };
        let is_free = |place: &RoomPlace| match self.members.get(place) {
            Some(member) => member.player_id.is_none() && !is_told(member),
            None => true,
        };
        RoomPlace::all().take(past.seats.into()).find(is_free)
    }

    /// Tells those who come late what was played before, a part at a time, `trip` being the longest way from one computer to another.
    pub fn follow_arrivals(&mut self, now: Duration, trip: Duration, letters: &mut Vec<Letter>) {
        for place in self.members.keys().copied().collect::<Vec<_>>() {
            let Some(member) = self.members.get(&place) else {
                continue;
            };
            let (Some(id), Some(arrival)) = (member.player_id, &member.arrival) else {
                continue;
            };
            if !arrival.hears() && member.data.is_some() {
                self.tell_past(place, id, trip, letters);
            }
            let arrival = self.members.get_mut(&place);
            let arrival = arrival.and_then(|member| member.arrival.as_mut());
            if let Some(arrival) = arrival
                && now.saturating_sub(arrival.told_at) >= LOG_REST
                && let Some(log) = arrival.logs.as_mut().and_then(VecDeque::pop_front)
            {
                arrival.told_at = now;
                letters.push((id, log));
            }
        }
    }

    /// Tells somebody where to take the game up, and what has happened since.
    fn tell_past(&mut self, own: RoomPlace, id: PublicKey, trip: Duration, letters: &mut Vec<Letter>) {
        let Some(past) = self.past.clone() else {
            return;
        };
        let others = || self.members.iter().filter(|(place, _)| **place != own);
        let players = || others().filter(|(_, member)| is_part(&past, member));
        let entrances = players().filter(|(place, _)| !past.places.contains_key(place));
        let mut entrances: Vec<_> = entrances
            .filter_map(|(place, member)| Some((member.first_tick?, *place, member)))
            .collect();
        entrances.sort_unstable_by_key(|(tick, place, _)| (*tick, *place));
        let logs = players().flat_map(|(place, member)| {
            let first = past.places.get(place).map_or(0, |past| past.given);
            parts(*place, first, member.book.ticks_from(first))
        });
        let mut logs: Vec<_> = logs.collect();
        // What everybody has done at about the same time comes together.
        logs.sort_by_key(|(part, _)| *part);
        let told = u32::try_from(entrances.len()).unwrap_or(u32::MAX);
        let mut tell = |message| letters.push((id, message));
        tell(HostMessage::Past {
            past: Box::new(past.clone()),
            entrances: self.entrances.saturating_sub(told),
            trip,
        });
        for (place, member) in others() {
            if let Some(data) = member.data.clone() {
                tell(HostMessage::Brought { place: *place, data });
            }
        }
        for (tick, place, member) in entrances {
            let name = member.player.name.clone();
            tell(HostMessage::Entered { place, name, tick });
        }
        let mut given = [GivenTicks::default(); RoomPlace::COUNT];
        for (place, member) in players() {
            let ticks = member.book.count();
            if member.player_id.is_none() {
                tell(HostMessage::Left { place: *place, ticks });
            }
            given[place.index()] = GivenTicks::from_tick(ticks);
        }
        if let Some(member) = self.members.get_mut(&own) {
            member.given = given;
            if let Some(arrival) = &mut member.arrival {
                let logs = logs.into_iter().map(|(_, log)| log);
                arrival.logs = Some(logs.chain([HostMessage::PastTold]).collect());
            }
        }
    }

    /// Lets somebody play who has played again what the others had.
    ///
    /// # Errors
    /// Fails when they have not been told everything.
    pub fn arrive(&mut self, place: RoomPlace, letters: &mut Vec<Letter>) -> Result<(), PeerFault> {
        let Some(member) = self.members.get(&place) else {
            return Err(PeerFault::OutOfPlace);
        };
        if !member.arrival.as_ref().is_some_and(Arrival::knows_all) {
            return Err(PeerFault::OutOfPlace);
        }
        let Some(tick) = self.latest_tick() else {
            return Err(PeerFault::OutOfPlace);
        };
        let tick = tick.saturating_add(NOTICE_TICKS);
        self.entrances += 1;
        for other in self.members.values_mut() {
            other.given[place.index()] = GivenTicks::default();
        }
        if let Some(member) = self.members.get_mut(&place) {
            info!(place = place.index(), tick, "a player comes into the game");
            (member.arrival, member.first_tick) = (None, Some(tick));
            let name = member.player.name.clone();
            let entered = HostMessage::Entered { place, name, tick };
            letters.extend(member.player_id.map(|id| (id, entered.clone())));
            self.tell_others(place, &entered, letters);
        }
        Ok(())
    }

    /// The first tick that nobody can have played, since what somebody does during it is not known.
    fn latest_tick(&self) -> Option<u32> {
        let players = self.members.values().filter(|member| member.plays());
        let ticks = players.filter_map(|member| Some(member.first_tick?.saturating_add(member.book.count())));
        ticks.min()
    }
}

/// Whether somebody has played since the game can be taken up.
fn is_part(past: &GamePast, member: &RoomMember) -> bool {
    let comes_later = member.first_tick.is_some_and(|tick| tick >= past.tick);
    past.places.contains_key(&member.player.place) || comes_later
}

/// What somebody has played, in parts that go in a message, each with its rank.
fn parts<'a>(
    place: RoomPlace,
    first: u32,
    frames: impl Iterator<Item = &'a InputFrame>,
) -> Vec<(usize, HostMessage)> {
    let frames: Vec<_> = frames.cloned().collect();
    let parts = frames.chunks(InputLog::LONGEST).enumerate();
    let parts = parts.filter_map(|(part, frames)| {
        let before = u32::try_from(part * InputLog::LONGEST).ok()?;
        match InputLog::pack(first.saturating_add(before), frames) {
            Ok(log) => Some((part, HostMessage::Log { place, log })),
            Err(error) => {
                warn!("what somebody has played cannot be told: {error}");
                None
            }
        }
    });
    parts.collect()
}
