use std::mem;
use std::time::Duration;

use super::PlayerHub;
use crate::account::{PlayerName, PublicKey};
use crate::friend::FriendTie;
use crate::hub::duel::Duel;
use crate::hub::player_hub::own_party;
use crate::hub::stay::Stay;
use crate::hub::{Errand, Lookup};
use crate::message::{FriendMessage, GuestMessage, HostMessage, Knock, PeerMessage, Refusal};
use crate::party::{MemberState, PartyPass, PartyState};

/// Longest time a player takes to go into the party of a friend.
pub(super) const ERRAND_TIME: Duration = Duration::from_secs(12);

impl PlayerHub {
    /// Goes to the party of a friend.
    pub(super) fn join(&mut self, name: &PlayerName, now: Duration) {
        let Some(friend) = self.friend_there(name) else {
            self.refuse(Refusal::Offline);
            return;
        };
        if self.is_together(&friend) {
            return;
        }
        self.errand = Some(Errand {
            friend,
            host: None,
            word: None,
            until: now + ERRAND_TIME,
        });
        self.knock_at(friend);
    }

    /// Goes to the party that a pass is for.
    pub(super) fn use_pass(&mut self, pass: PartyPass, now: Duration) {
        let party = self.party();
        let is_known = [party.pass, party.public_pass].contains(&Some(pass));
        // Another player only keeps one party.
        let is_there = *self.host() == pass.host && !self.is_house(&pass.host);
        if is_known || is_there || pass.host == self.own.id {
            return;
        }
        self.errand = Some(Errand {
            friend: pass.host,
            host: None,
            word: Some(pass.word),
            until: now + ERRAND_TIME,
        });
        self.knock_at(pass.host);
    }

    /// Asks a player to let this one in, as soon as this is what the player waits for.
    pub(super) fn knock_at(&mut self, door: PublicKey) {
        let Some(errand) = self.errand.filter(|errand| errand.door() == door) else {
            return;
        };
        let knock = Knock {
            fingerprint: self.own.fingerprint.clone(),
            is_ready: self.own.occupation.is_ready,
            // The word is only for the party it has been given for.
            word: errand.word.filter(|_| errand.host.is_none()),
            note: self.own.note.clone(),
        };
        self.tell_friend(door, FriendMessage::Knock(Box::new(knock)));
    }

    /// Goes on to the computer that keeps the party of the friend.
    pub(super) fn go_to_door(&mut self, friend: PublicKey, host: PublicKey) {
        let errand = self.errand.as_mut();
        let Some(errand) = errand.filter(|errand| errand.friend == friend && errand.host.is_none()) else {
            return;
        };
        errand.host = Some(host);
        self.knock_at(host);
    }

    /// Stops when the player cannot go into the party.
    pub(super) fn hear_shut(&mut self, door: PublicKey, refusal: Refusal) {
        if self.errand.is_some_and(|errand| errand.door() == door) {
            self.give_up(refusal);
        }
    }

    /// Lets a player into the party, or tells whoever keeps it that they come.
    pub(super) fn hear_knock(&mut self, peer: PublicKey, knock: Knock, now: Duration) {
        let friend = self.book.friend(&peer);
        let friend = friend.filter(|friend| friend.tie == FriendTie::Friend);
        let friend = friend.map(|friend| friend.name.clone());
        let is_duel = self.duel.is_some();
        if is_duel && self.duel.as_ref().map(Duel::opponent) != Some(peer) {
            self.tell_friend(peer, FriendMessage::Shut(Refusal::FullParty));
            return;
        }
        let party = match &self.stay {
            Stay::Own(party) => party,
            Stay::With { .. } => {
                let opponent = self.duel.as_ref().map(|duel| duel.contest.opponent.name.clone());
                if let Some(name) = opponent.or(friend) {
                    self.tell_host(GuestMessage::LetIn {
                        player: peer,
                        name,
                        has_same_game: is_duel,
                    });
                } else if knock.word.is_some() {
                    self.tell_friend(peer, FriendMessage::Shut(Refusal::GoneParty));
                }
                return;
            }
        };
        if is_duel && self.awaits_house() {
            // The server is about to keep the party, and the other player knocks again.
            return;
        }
        // The name is the one the friends know, whatever the player says.
        let awaited = party.awaited(&peer, now);
        let name = friend.or_else(|| awaited.map(|awaited| awaited.name.clone()));
        if let Some(name) = name {
            self.let_in(peer, name, &knock);
        } else if knock.word == Some(party.word()) && !is_duel {
            self.check_name(peer, knock);
        } else if knock.word.is_some() {
            self.tell_friend(peer, FriendMessage::Shut(Refusal::GoneParty));
        }
    }

    /// Lets somebody who has the word of the party in once it is sure that their name is theirs.
    fn check_name(&mut self, peer: PublicKey, knock: Knock) {
        let Some(known) = self.peers.get_mut(&peer) else {
            return;
        };
        // Whoever knocks twice is checked once.
        if known.knock.replace(knock).is_none() {
            self.lookups.push(Lookup::Check {
                name: known.name.clone(),
                key: peer,
            });
        }
    }

    /// Answers somebody who has the word of the party, now that their name is checked.
    pub(super) fn answer_knock(&mut self, peer: PublicKey, name: &PlayerName, is_theirs: bool) {
        let Some(knock) = self.peers.get_mut(&peer).and_then(|peer| peer.knock.take()) else {
            return;
        };
        let word = match &self.stay {
            Stay::Own(party) if self.duel.is_none() => Some(party.word()),
            Stay::Own(_) | Stay::With { .. } => None,
        };
        if !is_theirs {
            self.tell_friend(peer, FriendMessage::Shut(Refusal::NoAnswer));
        } else if word.is_some() && knock.word == word {
            self.let_in(peer, name.clone(), &knock);
        } else {
            self.tell_friend(peer, FriendMessage::Shut(Refusal::GoneParty));
        }
    }

    /// Lets somebody who can come into the party that this computer keeps, unless something is against it.
    fn let_in(&mut self, peer: PublicKey, name: PlayerName, knock: &Knock) {
        if let Stay::Own(party) = &mut self.stay
            && let Err(refusal) = party.let_in(peer, name, knock)
        {
            self.tell_friend(peer, FriendMessage::Shut(refusal));
        }
    }

    /// Follows the party that another computer keeps, into which it may have just let the player.
    pub(super) fn follow_party(&mut self, host: PublicKey, party: PartyState) {
        let house = self.house.as_mut().filter(|house| house.key == host);
        let is_house = house.is_some();
        let is_answer = house.is_some_and(|house| mem::take(&mut house.is_asked));
        let is_errand = !is_answer && self.errand.is_some_and(|errand| errand.door() == host);
        let is_alone = self.party().members.len() == 1;
        let is_new = match &self.stay {
            Stay::With {
                host: known,
                party: former,
            } if *known == host => former.pass != party.pass,
            _ if is_errand => {
                self.leave_others();
                true
            }
            Stay::Own(_) if is_answer && is_alone => true,
            // Somebody has come meanwhile, or the player does not want to go there any more.
            _ if is_house => {
                self.letters.push((host, PeerMessage::Guest(GuestMessage::Leave)));
                return;
            }
            _ => return,
        };
        if is_new {
            self.game = None;
            if is_errand {
                self.errand = None;
            }
            self.correct_readiness(&host, &party);
            self.correct_note(&party);
            // A party that somebody else has gathered is not the one that was about to be public.
            if mem::take(&mut self.is_next_public) && is_answer {
                self.letters
                    .push((host, PeerMessage::Guest(GuestMessage::Show(true))));
            }
        }
        let is_there = |friend: &PublicKey| party.members.iter().any(|member| member.key == *friend);
        self.invitations.retain(|friend| !is_there(friend));
        self.stay = Stay::With { host, party };
        self.is_party_stale = true;
    }

    /// Tells a computer whether the player waits to play, when it has changed while they came.
    fn correct_readiness(&mut self, host: &PublicKey, party: &PartyState) {
        let is_ready = self.own.occupation.is_ready;
        let own = party.members.get(party.own).map(|member| member.state);
        if own.is_some_and(|state| state != MemberState::Playing && (state == MemberState::Ready) != is_ready)
        {
            let message = GuestMessage::Ready(is_ready);
            self.letters.push((*host, PeerMessage::Guest(message)));
        }
    }

    /// Tells the others that the player goes elsewhere.
    fn leave_others(&mut self) {
        self.game = None;
        match &mut self.stay {
            Stay::Own(party) => {
                let guests = party.players().filter(|guest| *guest != self.own.id);
                for guest in guests.collect::<Vec<_>>() {
                    self.pass(guest, HostMessage::Over);
                }
            }
            Stay::With { .. } => self.tell_host(GuestMessage::Leave),
        }
    }

    /// Leaves the others, which leaves the player alone.
    pub(super) fn leave_party(&mut self) {
        if self.party().members.len() > 1 {
            self.leave_others();
            self.come_home();
        }
    }

    /// Is alone again.
    pub(super) fn come_home(&mut self) {
        self.game = None;
        self.stay = Stay::Own(Box::new(own_party(&self.own)));
        self.is_party_stale = true;
    }
}
