use std::sync::Arc;
use std::time::Duration;

use tracing::warn;

use super::PlayerHub;
use crate::account::PublicKey;
use crate::game::{GameLink, GameNews, ObeyedOrders, RunningGame};
use crate::hub::PeerFault;
use crate::hub::stay::Stay;
use crate::link::LinkNews;
use crate::message::{FriendMessage, GuestMessage, HostMessage, PeerMessage, PeerUpdate, Refusal};
use crate::room::RoomPlace;

impl PlayerHub {
    /// Whether a game of the party goes on.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        let has_room = matches!(&self.stay, Stay::Own(party) if party.has_game());
        has_room || self.game.is_some()
    }

    /// Tells something to the computer that keeps the party.
    pub(super) fn tell_host(&mut self, message: GuestMessage) {
        let host = *self.host();
        self.letters.push((host, PeerMessage::Guest(message)));
    }

    /// Uses what the computer that keeps a party says.
    pub(super) fn hear_host(&mut self, peer: PublicKey, message: HostMessage) -> Result<(), PeerFault> {
        if let HostMessage::Party(party) = message {
            // Another player is the first one of the party that their computer keeps.
            let is_placed = party.own > 0 || self.is_house(&peer);
            let is_right =
                is_placed && party.own < party.members.len() && party.members.len() <= RoomPlace::COUNT;
            if !is_right {
                return Err(PeerFault::OutOfPlace);
            }
            self.follow_party(peer, party);
            return Ok(());
        }
        // What was on its way when the player left the party.
        if !matches!(&self.stay, Stay::With { host, .. } if *host == peer) {
            return Ok(());
        }
        match message {
            HostMessage::Over => self.come_home(),
            HostMessage::Expelled => {
                self.come_home();
                self.refuse(Refusal::Expelled);
            }
            HostMessage::Open(friend) => self.tell_friend(friend, FriendMessage::Door(peer)),
            message => self.learn(message)?,
        }
        Ok(())
    }

    /// Tells something to the computer that keeps the party, which may be this one.
    pub(super) fn tell_keeper(&mut self, message: GuestMessage, now: Duration) {
        let own = self.own.id;
        if *self.host() != own {
            self.tell_host(message);
        } else if let Err(fault) = self.hear_guest(own, message, now) {
            self.go_on_alone(&fault);
        }
    }

    /// Tells the player or the game what whoever keeps the party says of a game.
    ///
    /// # Errors
    /// Fails when what is said of the past of the game has no meaning.
    pub(super) fn learn(&mut self, message: HostMessage) -> Result<(), PeerFault> {
        match message {
            HostMessage::Gathering { game, place, players } => {
                let (link, side) = GameLink::open(place, players, Arc::clone(&self.call));
                self.game = Some(RunningGame::new(game, side));
                self.news.push(LinkNews::Gathering(link));
            }
            HostMessage::Brought { place, data } => self.tell_game(GameNews::Brought { place, data }),
            HostMessage::Starting { trip } => {
                self.start_duel();
                self.tell_game(GameNews::Starting { trip });
            }
            HostMessage::Past {
                past,
                entrances,
                trip,
            } => {
                if let Some(game) = &mut self.game {
                    game.take_up(*past, entrances, trip);
                }
            }
            HostMessage::Log { place, log } => {
                if let Some(game) = &mut self.game {
                    game.read_log(place, &log).map_err(|_| PeerFault::OutOfPlace)?;
                }
            }
            HostMessage::PastTold => {
                if let Some(game) = &mut self.game {
                    game.know_past();
                }
            }
            HostMessage::Entered { place, name, tick } => {
                if let Some(game) = &mut self.game {
                    game.enter(place);
                    game.tell(GameNews::Entered { place, name, tick });
                }
            }
            HostMessage::Left { place, ticks } => self.tell_game(GameNews::Left { place, ticks }),
            HostMessage::Compared { place, state } => self.tell_game(GameNews::Compared { place, state }),
            HostMessage::Cancelled => {
                self.tell_game(GameNews::Cancelled);
                self.game = None;
            }
            HostMessage::Party(_) => self.is_party_stale = true,
            HostMessage::Here
            | HostMessage::Open(_)
            | HostMessage::Over
            | HostMessage::Expelled
            | HostMessage::Parties(_) => {}
        }
        Ok(())
    }

    fn tell_game(&self, news: GameNews) {
        if let Some(game) = &self.game {
            game.tell(news);
        }
    }

    /// Uses what another computer repeats during a game.
    ///
    /// # Errors
    /// Fails when it does not wait for the others.
    pub fn follow(&mut self, peer: &PublicKey, update: PeerUpdate) -> Result<(), PeerFault> {
        match (update, &self.stay) {
            (PeerUpdate::Guest(update), Stay::Own(_)) => self.follow_guest(peer, update),
            (PeerUpdate::Host(update), Stay::With { host, .. }) if host == peer => {
                if let Some(game) = &mut self.game {
                    game.receive(update);
                }
                Ok(())
            }
            // What was on its way when somebody left the party.
            (PeerUpdate::Guest(_), Stay::With { .. }) | (PeerUpdate::Host(_), _) => Ok(()),
        }
    }

    /// Passes what the player plays to the others, and gives what is to be repeated to them.
    pub fn play(&mut self, now: Duration) -> Vec<(PublicKey, PeerUpdate)> {
        let mut updates = Vec::new();
        if let Err(fault) = self.play_own(now, &mut updates) {
            self.go_on_alone(&fault);
        }
        for (player, update) in self.room_updates(now) {
            if player != self.own.id {
                updates.push((player, PeerUpdate::Host(update)));
            } else if let Some(game) = &mut self.game {
                game.receive(update);
            }
        }
        updates
    }

    /// Takes the player out of the game, whose others are told.
    pub(super) fn go_on_alone(&mut self, fault: &PeerFault) {
        warn!(%fault, "the player goes on alone");
        let Some(number) = self.game.take().map(|game| game.number()) else {
            return;
        };
        let own = self.own.id;
        if let Stay::Own(party) = &mut self.stay {
            let mut letters = Vec::new();
            party.leave_seat(&own, Some(number), &mut letters);
            self.pass_all(letters);
        } else {
            self.tell_host(GuestMessage::LeaveGame(number));
        }
    }

    /// Passes what the player plays to whoever keeps the party.
    fn play_own(
        &mut self,
        now: Duration,
        updates: &mut Vec<(PublicKey, PeerUpdate)>,
    ) -> Result<(), PeerFault> {
        let Some(game) = &mut self.game else {
            return Ok(());
        };
        let ObeyedOrders { messages, leaves } = game.obey()?;
        let update = game.update(now);
        if leaves {
            self.game = None;
        }
        let own = self.own.id;
        let is_own = *self.host() == own;
        for message in messages {
            if is_own {
                self.hear_guest(own, message, now)?;
            } else {
                self.tell_host(message);
            }
        }
        match update {
            Some(update) if is_own => self.follow_guest(&own, update)?,
            Some(update) if !leaves => updates.push((*self.host(), PeerUpdate::Guest(update))),
            _ => {}
        }
        Ok(())
    }
}
