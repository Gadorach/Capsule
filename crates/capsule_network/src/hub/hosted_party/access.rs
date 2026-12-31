use super::HostedParty;
use crate::account::PublicKey;
use crate::fingerprint::Fingerprint;
use crate::hub::host_room::Letter;
use crate::message::HostMessage;
use crate::party::{PartyPass, PartyWord, PublicParty};
use crate::room::RoomPlace;

impl HostedParty {
    /// Whether a word lets somebody in, which is the one of the party or, as long as everybody may come, the one they are given.
    pub fn opens_to(&self, word: PartyWord) -> bool {
        word == self.pass.word || self.public_word == Some(word)
    }

    /// What everybody goes in with, as long as they may.
    pub(super) fn public_pass(&self) -> Option<PartyPass> {
        let word = self.public_word?;
        Some(PartyPass { word, ..self.pass })
    }

    /// Lets everybody come or not, when the first player tells it.
    ///
    /// The word that everybody is given is of no use once they may not come any more, unlike the one of the party.
    pub(super) fn show(&mut self, player: &PublicKey, is_public: bool) {
        if self.is_first(player) && is_public != self.public_word.is_some() {
            self.public_word = is_public.then(PartyWord::draw);
            self.is_stale = true;
        }
    }

    /// The party as somebody sees it who looks for one, unless they cannot come into it.
    pub fn shown_to(&self, player: &PublicKey, fingerprint: &Fingerprint) -> Option<PublicParty> {
        let pass = self.public_pass()?;
        let first = self.guests.first()?;
        if self.is_full() || self.expelled.contains(player) {
            return None;
        }
        Some(PublicParty {
            pass,
            first: first.name.clone(),
            players: self.guests.len(),
            most: RoomPlace::COUNT,
            is_open: self.is_open(),
            note: first.note.clone(),
            difference: fingerprint.difference(&self.fingerprint),
        })
    }

    /// Takes somebody out who cannot come back by themselves, when the first player asks for it, and tells whether they have left.
    pub fn expel(&mut self, player: &PublicKey, other: &PublicKey, letters: &mut Vec<Letter>) -> bool {
        let is_there = self.guest(other).is_some();
        if !self.is_first(player) || player == other || !is_there {
            return false;
        }
        self.expelled.insert(*other);
        self.lose(other, letters);
        letters.push((*other, HostMessage::Expelled));
        true
    }

    /// Lets somebody come again who has been sent away, when the first player has asked them to come.
    pub(super) fn invite(&mut self, player: &PublicKey, other: &PublicKey) {
        if self.is_first(player) {
            self.expelled.remove(other);
        }
    }
}
