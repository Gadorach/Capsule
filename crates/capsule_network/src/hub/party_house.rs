use std::collections::BTreeMap;
use std::mem;
use std::time::Duration;

use super::guest::Guest;
use super::hosted_party::HostedParty;
use super::{AllowanceRule, Letter, PeerFault, host_room};
use crate::account::{PlayerName, PublicKey};
use crate::fingerprint::Fingerprint;
use crate::message::{FriendMessage, GuestMessage, HostMessage, Knock, PeerMessage, PeerUpdate, Refusal};
use crate::party::{MemberNote, PublicParty};
use visitor::Visitor;

mod visitor;

#[cfg(test)]
mod tests;

/// The parties that the server keeps, which go on without whoever has gathered them.
///
/// The server only passes what the players say to each other, and needs nothing of the game.
#[derive(Debug)]
pub struct PartyHouse {
    /// What the computers know the server by.
    id: PublicKey,
    /// The players whose computers are there.
    visitors: BTreeMap<PublicKey, Visitor>,
    /// The parties by their numbers.
    parties: BTreeMap<u64, HostedParty>,
    /// The number of the last party.
    last_party: u64,
    letters: Vec<Letter>,
}

impl PartyHouse {
    /// Nobody, on a server that the computers know by a key.
    #[must_use]
    pub const fn new(id: PublicKey) -> Self {
        Self {
            id,
            visitors: BTreeMap::new(),
            parties: BTreeMap::new(),
            last_party: 0,
            letters: Vec::new(),
        }
    }

    /// Whether a party plays, or is about to.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.parties.values().any(HostedParty::has_game)
    }

    /// Lets in a player who has an account, who has left everything when they were already there.
    pub fn enter(&mut self, player: PublicKey, name: PlayerName) {
        self.leave(&player);
        self.visitors.insert(player, Visitor::new(name));
        self.letters.push((player, PeerMessage::Host(HostMessage::Here)));
    }

    /// Follows a player whose computer is not there any more.
    pub fn leave(&mut self, player: &PublicKey) {
        self.leave_party(player);
        self.visitors.remove(player);
    }

    /// Remembers how long a message takes to go to a player and back.
    pub fn measure(&mut self, player: &PublicKey, round_trip: Duration) {
        if let Some(visitor) = self.visitors.get_mut(player) {
            visitor.round_trip = round_trip;
        }
    }

    /// Uses what a player says.
    ///
    /// # Errors
    /// Fails when their computer does not talk as the game does.
    pub fn hear(&mut self, player: PublicKey, message: PeerMessage, now: Duration) -> Result<(), PeerFault> {
        let visitor = self.visitors.get_mut(&player).ok_or(PeerFault::OutOfPlace)?;
        if !visitor.talk.spend(AllowanceRule::TALK, now) {
            return Err(PeerFault::Talkative);
        }
        match message {
            // The account has already told the name.
            PeerMessage::Greeting(_) => Ok(()),
            PeerMessage::Guest(GuestMessage::Gather {
                fingerprint,
                is_ready,
                note,
            }) => {
                self.gather(player, *fingerprint, is_ready, note);
                Ok(())
            }
            PeerMessage::Guest(GuestMessage::AskParties(fingerprint)) => {
                self.tell_parties(player, &fingerprint, now);
                Ok(())
            }
            PeerMessage::Guest(GuestMessage::Expel(other)) => self.expel(&player, &other),
            PeerMessage::Guest(GuestMessage::Leave) => {
                self.leave_party(&player);
                Ok(())
            }
            PeerMessage::Guest(message) => self.with_party(&player, |party, letters| {
                party.hear(player, message, now, letters)
            }),
            PeerMessage::Friend(FriendMessage::Knock(knock)) => {
                self.answer_knock(player, &knock, now);
                Ok(())
            }
            PeerMessage::Friend(_) | PeerMessage::Host(_) => Err(PeerFault::OutOfPlace),
        }
    }

    /// Uses what a player repeats during a game.
    ///
    /// # Errors
    /// Fails when their computer does not wait for the others.
    pub fn follow(&mut self, player: &PublicKey, update: PeerUpdate) -> Result<(), PeerFault> {
        match update {
            PeerUpdate::Guest(update) => self.with_party(player, |party, _| party.follow(player, update)),
            PeerUpdate::Host(_) => Err(PeerFault::OutOfPlace),
        }
    }

    /// Follows the games, and gives what is to be repeated to those who play.
    pub fn play(&mut self, now: Duration) -> Vec<(PublicKey, PeerUpdate)> {
        let visitors = &self.visitors;
        let round_trip = |player: &PublicKey| visitors.get(player).map(|visitor| visitor.round_trip);
        let known_trip = |player: &PublicKey| round_trip(player).filter(|trip| !trip.is_zero());
        let mut updates = Vec::new();
        let mut letters = Vec::new();
        for party in self.parties.values_mut() {
            party.follow_time(now);
            party.follow_trips(now, known_trip);
            updates.extend(party.updates(now, round_trip, &mut letters));
        }
        self.post(letters);
        let updates = updates.into_iter();
        updates
            .map(|(player, update)| (player, PeerUpdate::Host(update)))
            .collect()
    }

    /// Takes what the players are to be told.
    pub fn take_letters(&mut self) -> Vec<Letter> {
        let mut letters = Vec::new();
        for party in self.parties.values_mut() {
            party.tell_changes(&mut letters);
        }
        self.post(letters);
        mem::take(&mut self.letters)
    }

    fn post(&mut self, letters: Vec<host_room::Letter>) {
        let letters = letters.into_iter();
        self.letters
            .extend(letters.map(|(player, message)| (player, PeerMessage::Host(message))));
    }

    /// Does something with the party of a player, what comes too late from somebody who has left it being nothing.
    fn with_party(
        &mut self,
        player: &PublicKey,
        act: impl FnOnce(&mut HostedParty, &mut Vec<host_room::Letter>) -> Result<(), PeerFault>,
    ) -> Result<(), PeerFault> {
        let number = self.visitors.get(player).and_then(|visitor| visitor.party);
        let Some(party) = number.and_then(|number| self.parties.get_mut(&number)) else {
            return Ok(());
        };
        let mut letters = Vec::new();
        let outcome = act(party, &mut letters);
        self.post(letters);
        outcome
    }

    /// Keeps a party for a player who is alone, and who leaves the one where they were.
    fn gather(&mut self, player: PublicKey, fingerprint: Fingerprint, is_ready: bool, note: MemberNote) {
        self.leave_party(&player);
        let Some(visitor) = self.visitors.get_mut(&player) else {
            return;
        };
        self.last_party += 1;
        visitor.party = Some(self.last_party);
        let first = Guest {
            id: player,
            name: visitor.name.clone(),
            is_ready,
            note,
            trip: None,
            seat: None,
        };
        let party = HostedParty::alone(self.id, first, fingerprint);
        self.parties.insert(self.last_party, party);
    }

    /// Tells a player which other parties everybody may come into, the newest first, unless they have just asked too often.
    fn tell_parties(&mut self, player: PublicKey, fingerprint: &Fingerprint, now: Duration) {
        let Some(visitor) = self.visitors.get_mut(&player) else {
            return;
        };
        if !visitor.search.spend(AllowanceRule::SEARCH, now) {
            return;
        }
        let own = visitor.party;
        let parties = self.parties.iter().rev();
        let others = parties.filter(|(number, _)| Some(**number) != own);
        let shown = others.filter_map(|(_, party)| party.shown_to(&player, fingerprint));
        let told = HostMessage::Parties(shown.take(PublicParty::MOST).collect());
        self.letters.push((player, PeerMessage::Host(told)));
    }

    /// Takes somebody out of a party when its first player asks for it.
    fn expel(&mut self, player: &PublicKey, other: &PublicKey) -> Result<(), PeerFault> {
        let mut has_left = false;
        self.with_party(player, |party, letters| {
            has_left = party.expel(player, other, letters);
            Ok(())
        })?;
        if let Some(visitor) = self.visitors.get_mut(other).filter(|_| has_left) {
            visitor.party = None;
        }
        Ok(())
    }

    /// Lets a player into the party whose word they have, or where somebody has told that they come.
    fn answer_knock(&mut self, player: PublicKey, knock: &Knock, now: Duration) {
        let has_word = |party: &HostedParty| knock.word.is_some_and(|word| party.opens_to(word));
        let named = self.parties.iter().find(|(_, party)| has_word(party));
        let named = named.map(|(number, _)| *number);
        // The last one who has told it is the one the player comes for.
        let awaited = self.parties.iter().filter(|_| knock.word.is_none());
        let awaited =
            awaited.filter_map(|(number, party)| Some((party.awaited(&player, now)?.until, *number)));
        let found = named.or_else(|| awaited.max().map(|(_, number)| number));
        let Some(visitor) = self.visitors.get(&player) else {
            return;
        };
        let (name, former) = (visitor.name.clone(), visitor.party);
        let party = found.and_then(|number| Some((number, self.parties.get_mut(&number)?)));
        let entered = match party {
            Some((number, party)) => party.let_in(player, name, knock).map(|()| number),
            None => Err(Refusal::GoneParty),
        };
        match entered {
            Ok(number) if former == Some(number) => {}
            Ok(number) => {
                self.leave_party(&player);
                if let Some(visitor) = self.visitors.get_mut(&player) {
                    visitor.party = Some(number);
                }
            }
            Err(refusal) => {
                let shut = FriendMessage::Shut(refusal);
                self.letters.push((player, PeerMessage::Friend(shut)));
            }
        }
    }

    /// Takes a player out of their party, which is over once nobody is there.
    fn leave_party(&mut self, player: &PublicKey) {
        let number = self.visitors.get_mut(player);
        let Some(number) = number.and_then(|visitor| visitor.party.take()) else {
            return;
        };
        let Some(party) = self.parties.get_mut(&number) else {
            return;
        };
        let mut letters = Vec::new();
        party.lose(player, &mut letters);
        if party.is_empty() {
            self.parties.remove(&number);
        }
        self.post(letters);
    }
}
