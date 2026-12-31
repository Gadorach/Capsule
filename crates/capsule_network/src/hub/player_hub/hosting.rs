use std::time::Duration;

use super::PlayerHub;
use crate::account::PublicKey;
use crate::hub::PeerFault;
use crate::hub::stay::Stay;
use crate::link::LinkNews;
use crate::message::{GuestMessage, GuestUpdate, HostMessage, HostUpdate, PeerMessage};
use crate::service::PlayerRequest;

impl PlayerHub {
    /// Tells something to somebody of the party that this computer keeps, who may be its own player.
    pub(super) fn pass(&mut self, player: PublicKey, message: HostMessage) {
        if player == self.own.id {
            if let Err(fault) = self.learn(message) {
                self.go_on_alone(&fault);
            }
        } else if self.peers.contains_key(&player) {
            self.letters.push((player, PeerMessage::Host(message)));
        }
    }

    pub(super) fn pass_all(&mut self, letters: Vec<(PublicKey, HostMessage)>) {
        for (player, message) in letters {
            self.pass(player, message);
        }
    }

    /// Tells the player who is in the party.
    pub(super) fn tell_party(&mut self) {
        let state = self.party();
        // Whoever plays with the player may need what the player has won.
        let others = state.members.iter().map(|member| member.key);
        let others = others.filter(|member| *member != self.own.id).collect();
        self.requests.push(PlayerRequest::Lend(others));
        self.news.push(LinkNews::Party(state));
    }

    /// Uses what somebody says of the party that this computer keeps.
    pub(super) fn hear_guest(
        &mut self,
        player: PublicKey,
        message: GuestMessage,
        now: Duration,
    ) -> Result<(), PeerFault> {
        let Stay::Own(party) = &mut self.stay else {
            return Ok(());
        };
        let mut letters = Vec::new();
        let heard = party.hear(player, message, now, &mut letters);
        self.pass_all(letters);
        heard
    }

    /// Takes a player out of the party that this computer keeps.
    pub(super) fn lose_guest(&mut self, player: &PublicKey) {
        if let Stay::Own(party) = &mut self.stay {
            let mut letters = Vec::new();
            party.lose(player, &mut letters);
            self.pass_all(letters);
        }
    }

    /// Takes what somebody plays.
    pub(super) fn follow_guest(&mut self, player: &PublicKey, update: GuestUpdate) -> Result<(), PeerFault> {
        match &mut self.stay {
            Stay::Own(party) => party.follow(player, update),
            Stay::With { .. } => Ok(()),
        }
    }

    /// What those who play are to be told of what the others do.
    pub(super) fn room_updates(&mut self, now: Duration) -> Vec<(PublicKey, HostUpdate)> {
        let Stay::Own(party) = &mut self.stay else {
            return Vec::new();
        };
        let peers = &self.peers;
        let own = self.own.id;
        party.follow_trips(now, |player| {
            if *player == own {
                return Some(Duration::ZERO);
            }
            let round_trip = peers.get(player).map(|peer| peer.round_trip);
            round_trip.filter(|trip| !trip.is_zero())
        });
        let mut letters = Vec::new();
        let round_trip = |player: &PublicKey| peers.get(player).map(|peer| peer.round_trip);
        let updates = party.updates(now, round_trip, &mut letters);
        self.pass_all(letters);
        updates
    }
}
