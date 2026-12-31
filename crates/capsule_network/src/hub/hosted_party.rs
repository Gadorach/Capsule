use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::time::Duration;

use super::PeerFault;
use super::awaited::Awaited;
use super::guest::Guest;
use super::host_room::{HostRoom, Letter};
use super::pace::Pace;
use crate::account::{PlayerName, PublicKey};
use crate::fingerprint::Fingerprint;
use crate::message::{GuestMessage, HostMessage, Knock, Refusal};
use crate::party::{PartyMember, PartyPass, PartyState, PartyWord};
use crate::room::{GameNumber, RoomPlace};

mod access;
mod games;
mod trips;

/// Longest time a player whom somebody of the party lets in takes to come.
const AWAITED_TIME: Duration = Duration::from_secs(20);
/// Shortest time between two times everybody is told what the others show, however many of them change it.
const NOTE_TIME: Duration = Duration::from_millis(200);

/// A party, and the game it plays, as the computer that keeps it knows them.
///
/// This is the server, or the computer of the first player when there is no server.
#[derive(Debug)]
pub struct HostedParty {
    /// Everybody in the order they have come, the first one choosing what is played.
    guests: Vec<Guest>,
    /// Those who are about to come.
    awaited: BTreeMap<PublicKey, Awaited>,
    /// What lets others in.
    pass: PartyPass,
    /// What lets everybody in, as long as they may come.
    public_word: Option<PartyWord>,
    /// Those whom the first player has sent away.
    expelled: BTreeSet<PublicKey>,
    /// What the games of everybody are made of.
    fingerprint: Fingerprint,
    /// The game that the party plays.
    room: Option<HostRoom>,
    /// The number of the last game.
    last_game: GameNumber,
    /// Whether the others have been told that they can come into the game.
    is_told_open: bool,
    /// When everybody is told what somebody shows.
    notes: Pace,
    /// When everybody was told how far somebody is for the last time.
    trips_told_at: Option<Duration>,
    /// Whether something has changed since everybody was told who is there.
    is_stale: bool,
}

impl HostedParty {
    /// Somebody alone, whose party is kept by a computer.
    pub fn alone(host: PublicKey, first: Guest, fingerprint: Fingerprint) -> Self {
        Self {
            guests: vec![first],
            awaited: BTreeMap::new(),
            pass: PartyPass {
                host,
                word: PartyWord::draw(),
            },
            public_word: None,
            expelled: BTreeSet::new(),
            fingerprint,
            room: None,
            last_game: GameNumber::default(),
            is_told_open: false,
            notes: Pace::new(NOTE_TIME),
            trips_told_at: None,
            is_stale: true,
        }
    }

    /// Whether a game has a place for everybody and for nobody else.
    const fn is_full(&self) -> bool {
        self.guests.len() >= RoomPlace::COUNT
    }

    /// Whether somebody is the first player, who chooses what is played.
    fn is_first(&self, player: &PublicKey) -> bool {
        self.guests.first().is_some_and(|first| first.id == *player)
    }

    /// Whether nobody is there any more.
    pub const fn is_empty(&self) -> bool {
        self.guests.is_empty()
    }

    /// Whether the party plays, or is about to.
    pub const fn has_game(&self) -> bool {
        self.room.is_some()
    }

    /// Whether somebody is there or is about to come.
    pub fn is_about(&self, player: &PublicKey) -> bool {
        self.awaited.contains_key(player) || self.players().any(|other| other == *player)
    }

    /// The word that lets others in.
    pub const fn word(&self) -> PartyWord {
        self.pass.word
    }

    /// Everybody.
    pub fn players(&self) -> impl Iterator<Item = PublicKey> {
        self.guests.iter().map(|guest| guest.id)
    }

    /// The party as its first player sees it.
    pub fn state(&self) -> PartyState {
        let guests = self.guests.iter();
        let members = guests.map(|guest| PartyMember {
            key: guest.id,
            name: guest.name.clone(),
            state: guest.state(),
            note: guest.note.clone(),
            trip: guest.trip,
        });
        PartyState {
            members: members.collect(),
            own: 0,
            is_open: self.is_open(),
            pass: Some(self.pass),
            public_pass: self.public_pass(),
        }
    }

    /// Whether the others can come into the game that goes on.
    fn is_open(&self) -> bool {
        self.room.as_ref().is_some_and(HostRoom::is_open)
    }

    fn guest(&mut self, id: &PublicKey) -> Option<&mut Guest> {
        self.guests.iter_mut().find(|guest| guest.id == *id)
    }

    /// Tells everybody who is there, if something has changed since the last time.
    pub fn tell_changes(&mut self, letters: &mut Vec<Letter>) {
        let is_open = self.is_open();
        self.is_stale |= mem::replace(&mut self.is_told_open, is_open) != is_open;
        if !mem::take(&mut self.is_stale) {
            return;
        }
        let state = self.state();
        letters.extend(self.players().enumerate().map(|(own, player)| {
            let state = PartyState { own, ..state.clone() };
            (player, HostMessage::Party(state))
        }));
    }

    /// Uses what somebody of the party says, or what comes too late from somebody who was there.
    ///
    /// # Errors
    /// Fails when it is not the time for it.
    pub fn hear(
        &mut self,
        player: PublicKey,
        message: GuestMessage,
        now: Duration,
        letters: &mut Vec<Letter>,
    ) -> Result<(), PeerFault> {
        let is_full = self.is_full();
        let Some(guest) = self.guest(&player) else {
            return Ok(());
        };
        match message {
            // The party is there already, and only a server knows other ones.
            GuestMessage::Gather { .. } | GuestMessage::AskParties(_) => {}
            GuestMessage::Ready(is_ready) => {
                guest.is_ready = is_ready;
                self.is_stale = true;
            }
            GuestMessage::Note(note) => {
                guest.note = note;
                self.notes.ask();
            }
            GuestMessage::Show(is_public) => self.show(&player, is_public),
            GuestMessage::Invite(other) => self.invite(&player, &other),
            GuestMessage::Expel(other) => {
                self.expel(&player, &other, letters);
            }
            GuestMessage::LetIn {
                player: other,
                name,
                has_same_game,
            } => {
                // The one who knocks learns that there is no room.
                if !is_full || self.awaited.len() < RoomPlace::COUNT {
                    let awaited = Awaited {
                        name,
                        has_same_game,
                        until: now + AWAITED_TIME,
                    };
                    self.expect(other, awaited);
                    letters.push((player, HostMessage::Open(other)));
                }
            }
            GuestMessage::Leave => self.lose(&player, letters),
            GuestMessage::Start => self.start(&player, now, letters),
            GuestMessage::Bring { game, data } => {
                if let Some((room, place)) = self.seat(&player, game) {
                    room.bring(place, data, letters)?;
                }
            }
            GuestMessage::Keep { game, past } => {
                if let Some((room, place)) = self.seat(&player, game) {
                    room.keep(place, *past);
                }
            }
            GuestMessage::Compare { game, state } => {
                if let Some((room, place)) = self.seat(&player, game) {
                    room.compare(place, state, letters)?;
                }
            }
            GuestMessage::Enter(wants) => {
                let name = guest.name.clone();
                if let Some(room) = &mut self.room {
                    room.ask(player, &name, wants);
                }
            }
            GuestMessage::Arrive(game) => {
                if let Some((room, place)) = self.seat(&player, game) {
                    room.arrive(place, letters)?;
                }
            }
            GuestMessage::LeaveGame(game) => self.leave_seat(&player, Some(game), letters),
        }
        Ok(())
    }

    /// Lets somebody come who is about to.
    pub fn expect(&mut self, player: PublicKey, awaited: Awaited) {
        self.awaited.insert(player, awaited);
    }

    /// Somebody who is about to come, as long as it does not take too long.
    pub fn awaited(&self, player: &PublicKey, now: Duration) -> Option<&Awaited> {
        self.awaited.get(player).filter(|awaited| now <= awaited.until)
    }

    /// Forgets those who take too long to come, and tells what somebody shows once it is time to.
    pub fn follow_time(&mut self, now: Duration) {
        self.awaited.retain(|_, awaited| now <= awaited.until);
        self.is_stale |= self.notes.take(now);
    }

    /// Lets a player in.
    ///
    /// # Errors
    /// Fails when there is no place, when the player has another game, or when they have been sent away.
    pub fn let_in(&mut self, player: PublicKey, name: PlayerName, knock: &Knock) -> Result<(), Refusal> {
        if self.guest(&player).is_some() {
            return Ok(());
        }
        if self.expelled.contains(&player) {
            return Err(Refusal::Expelled);
        }
        let awaited = self.awaited.get(&player);
        let has_same_game =
            awaited.is_some_and(|awaited| awaited.has_same_game) || knock.fingerprint == self.fingerprint;
        if self.is_full() {
            return Err(Refusal::FullParty);
        }
        if !has_same_game {
            return Err(Refusal::OtherGame(Box::new(self.fingerprint.clone())));
        }
        self.awaited.remove(&player);
        self.guests.push(Guest {
            id: player,
            name,
            is_ready: knock.is_ready,
            note: knock.note.clone(),
            trip: None,
            seat: None,
        });
        self.is_stale = true;
        Ok(())
    }

    /// Takes a player out, whose place as the first one goes to the next one.
    pub fn lose(&mut self, player: &PublicKey, letters: &mut Vec<Letter>) {
        self.leave_seat(player, None, letters);
        if let Some(room) = &mut self.room {
            room.forget_awaiting(player);
        }
        let count = self.guests.len();
        self.guests.retain(|guest| guest.id != *player);
        self.is_stale |= self.guests.len() != count;
    }
}
