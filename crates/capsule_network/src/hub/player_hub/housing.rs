use super::PlayerHub;
use crate::account::PublicKey;
use crate::hub::PeerFault;
use crate::hub::stay::Stay;
use crate::link::LinkNews;
use crate::message::{FriendMessage, GuestMessage, HostMessage, PeerMessage};
use crate::party::PublicParty;

impl PlayerHub {
    /// Whether this is the server that keeps the parties.
    pub(super) fn is_house(&self, key: &PublicKey) -> bool {
        self.house.is_some_and(|house| house.key == *key)
    }

    /// Whether the server is about to tell the party that it keeps for the player.
    pub(super) fn awaits_house(&self) -> bool {
        self.house.is_some_and(|house| house.is_asked)
    }

    /// Uses what the server that keeps the parties says.
    pub(super) fn hear_house(&mut self, house: PublicKey, message: PeerMessage) -> Result<(), PeerFault> {
        match message {
            PeerMessage::Host(HostMessage::Here) => {
                if let Some(house) = &mut self.house {
                    house.is_there = true;
                }
                self.knock_at(house);
                Ok(())
            }
            PeerMessage::Host(HostMessage::Parties(parties)) => {
                if parties.len() > PublicParty::MOST {
                    return Err(PeerFault::OutOfPlace);
                }
                self.news.push(LinkNews::Parties(Some(parties)));
                Ok(())
            }
            PeerMessage::Host(message) => self.hear_host(house, message),
            PeerMessage::Friend(FriendMessage::Shut(refusal)) => {
                self.hear_shut(house, refusal);
                Ok(())
            }
            PeerMessage::Greeting(_) | PeerMessage::Friend(_) | PeerMessage::Guest(_) => {
                Err(PeerFault::OutOfPlace)
            }
        }
    }

    /// Asks the server to keep the party of a player who is alone, so that it goes on without them once others have come.
    pub(super) fn ask_house(&mut self) {
        let is_alone = matches!(&self.stay, Stay::Own(party) if party.players().count() == 1);
        let is_free = is_alone && self.errand.is_none();
        let house = self.house.as_mut();
        let Some(house) = house.filter(|house| is_free && house.is_there && !house.is_asked) else {
            return;
        };
        house.is_asked = true;
        let gather = GuestMessage::Gather {
            fingerprint: Box::new(self.own.fingerprint.clone()),
            is_ready: self.own.occupation.is_ready,
            note: self.own.note.clone(),
        };
        self.letters.push((house.key, PeerMessage::Guest(gather)));
    }
}
