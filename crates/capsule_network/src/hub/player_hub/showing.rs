use std::time::Duration;

use super::PlayerHub;
use crate::account::{PlayerName, PublicKey};
use crate::message::{GuestMessage, PeerMessage};
use crate::party::{MemberNote, PartyState};

/// Shortest time between two times whoever keeps the party is told what the player shows, for the player to have more to say than that.
pub(super) const NOTE_TIME: Duration = Duration::from_millis(250);
/// Shortest time between two times the server is asked which parties everybody may come into.
pub(super) const SEARCH_TIME: Duration = Duration::from_secs(1);

impl PlayerHub {
    /// Remembers what the player shows, for whoever keeps the party to know it soon.
    pub(super) fn show_note(&mut self, note: MemberNote) {
        if self.own.note != note {
            self.own.note = note;
            self.notes.ask();
        }
    }

    /// Lets everybody come into the party or not, as soon as the server keeps it.
    pub(super) fn show_party(&mut self, is_public: bool) {
        if self.is_house(self.host()) {
            self.tell_host(GuestMessage::Show(is_public));
        } else {
            // Nobody else than those who are already there comes into a party that the server does not keep.
            self.is_next_public = is_public && self.party().members.len() == 1;
        }
    }

    /// Tells what the player shows, and asks which parties there are, when it is time to.
    pub(super) fn follow_shown(&mut self, now: Duration) {
        if self.notes.take(now) {
            let note = GuestMessage::Note(self.own.note.clone());
            self.tell_keeper(note, now);
        }
        if let Some(house) = self.house.filter(|house| house.is_there)
            && self.searches.take(now)
        {
            let fingerprint = Box::new(self.own.fingerprint.clone());
            let message = GuestMessage::AskParties(fingerprint);
            self.letters.push((house.key, PeerMessage::Guest(message)));
        }
    }

    /// Tells a computer that has just let the player in what the player shows, when it has changed while they came.
    pub(super) fn correct_note(&mut self, party: &PartyState) {
        let own = party.members.get(party.own);
        if own.is_some_and(|own| own.note != self.own.note) {
            self.notes.ask();
        }
    }

    /// Sends somebody away from the party, unless a battle that counts is what it is for.
    pub(super) fn expel(&mut self, name: &PlayerName, now: Duration) {
        let party = self.party();
        if party.own > 0 || self.duel.is_some() {
            return;
        }
        let mut others = party.members.iter().skip(1);
        if let Some(other) = others.find(|other| other.name.folded() == name.folded()) {
            self.tell_keeper(GuestMessage::Expel(other.key), now);
        }
    }

    /// Lets a friend come again whom the player may have sent away.
    pub(super) fn welcome_back(&mut self, friend: PublicKey, now: Duration) {
        if self.party().own == 0 {
            self.tell_keeper(GuestMessage::Invite(friend), now);
        }
    }
}
