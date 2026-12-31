use std::time::Duration;

use tracing::info;

use super::PlayerHub;
use crate::account::{PlayerName, PublicKey, Vow};
use crate::friend::{FriendEntry, FriendPresence, FriendState, FriendTie, Occupation, PartedPlayer};
use crate::hub::peer::Peer;
use crate::hub::{Lookup, LookupAnswer};
use crate::message::{FriendMessage, Greeting, GuestMessage, Presence, Refusal};

impl PlayerHub {
    /// Welcomes a computer that has just come, each one having told what the other player is for its own.
    pub(super) fn meet(&mut self, peer: PublicKey, greeting: Greeting, now: Duration) {
        let Greeting {
            name,
            tie,
            vow,
            given,
        } = greeting;
        self.peers.insert(peer, Peer::new(name.clone(), now));
        let vow = vow.filter(|vow| peer.has_vowed(&self.own.id, vow));
        let own_tie = self.book.tie(&peer);
        match (own_tie, tie) {
            (Some(FriendTie::Asked | FriendTie::Friend), Some(FriendTie::Asked | FriendTie::Friend)) => {
                self.agree(peer, vow);
            }
            // The other player has lost what they had answered.
            (Some(FriendTie::Friend), Some(FriendTie::Asks)) => self.write_tie(peer, FriendTie::Asked, None),
            // They do not ask any more.
            (Some(FriendTie::Asks), None) => {
                self.book.forget(&peer);
                self.change_book();
            }
            // The other player finds out that they are friends, or tells that they are not any more.
            (Some(FriendTie::Friend), None) => self.greet_friend(peer),
            // The other player had been greeted before this one asked.
            (Some(FriendTie::Asked), None) => {
                let vow = self.own.key.vow(&peer);
                self.tell_friend(peer, FriendMessage::Befriend(vow));
            }
            // One of them has not answered yet, or they are nothing for each other.
            (Some(FriendTie::Asked), Some(FriendTie::Asks))
            | (Some(FriendTie::Asks), Some(_))
            | (None, None) => {}
            (None, Some(FriendTie::Asks)) => self.tell_friend(peer, FriendMessage::Unfriend),
            (None, Some(FriendTie::Asked)) => match self.book.parting(&peer) {
                // They ask once more after they have learnt that they were no friends any more.
                Some(true) | None => self.hear_request(peer, vow),
                Some(false) => self.tell_parting(peer),
            },
            (None, Some(FriendTie::Friend)) => {
                let has_vowed = given.is_some_and(|given| self.own.id.has_vowed(&peer, &given));
                if has_vowed && self.book.parting(&peer).is_none() && !self.book.is_full() {
                    info!("a friend is found again");
                    self.book.write(FriendEntry {
                        name: name.clone(),
                        key: peer,
                        tie: FriendTie::Friend,
                        vow,
                    });
                    self.change_book();
                    self.greet_friend(peer);
                } else {
                    self.tell_parting(peer);
                }
            }
        }
        self.rename(peer, name);
        self.are_friends_stale = true;
        self.knock_at(peer);
    }

    /// Uses the letters of a name as its player writes them.
    fn rename(&mut self, peer: PublicKey, name: PlayerName) {
        let friend = self.book.friend(&peer);
        let friend = friend.filter(|friend| friend.name != name && friend.name.folded() == name.folded());
        if let Some(friend) = friend.cloned() {
            self.book.write(FriendEntry { name, ..friend });
            self.change_book();
        }
    }

    pub(super) const fn change_book(&mut self) {
        (self.is_book_new, self.are_friends_stale) = (true, true);
    }

    fn write_tie(&mut self, peer: PublicKey, tie: FriendTie, vow: Option<Vow>) {
        if let Some(friend) = self.book.friend(&peer).cloned() {
            let vow = vow.or(friend.vow);
            self.book.write(FriendEntry { tie, vow, ..friend });
            self.change_book();
        }
    }

    /// Makes a friend of a player who is in the list and whose computer is there.
    fn agree(&mut self, peer: PublicKey, vow: Option<Vow>) {
        self.write_tie(peer, FriendTie::Friend, vow);
        self.greet_friend(peer);
    }

    /// Tells a friend what the player does.
    fn greet_friend(&mut self, peer: PublicKey) {
        let presence = self.presence();
        self.tell_friend(peer, FriendMessage::Does(presence));
    }

    /// Tells another player that they are not a friend.
    fn tell_parting(&mut self, peer: PublicKey) {
        self.book.part(PartedPlayer {
            key: peer,
            is_told: true,
        });
        self.is_book_new = true;
        self.tell_friend(peer, FriendMessage::Unfriend);
    }

    /// Shows that another player wants to be a friend, once it is sure that their name is theirs.
    fn hear_request(&mut self, peer: PublicKey, vow: Option<Vow>) {
        let Some(known) = self.peers.get_mut(&peer) else {
            return;
        };
        if vow.is_none() || self.book.is_full() {
            return;
        }
        // Whoever asks twice is checked once.
        let is_checked = known.request.is_some();
        known.request = vow;
        if !is_checked {
            self.lookups.push(Lookup::Check {
                name: known.name.clone(),
                key: peer,
            });
        }
    }

    /// Uses what the directory of the names tells.
    pub fn learn_name(&mut self, lookup: Lookup, answer: LookupAnswer) {
        match (lookup, answer) {
            (Lookup::Find(_), LookupAnswer::Silent) => self.refuse(Refusal::NoAnswer),
            (Lookup::Find(_), LookupAnswer::Unknown) => self.refuse(Refusal::UnknownPlayer),
            (Lookup::Find(name), LookupAnswer::Known(key)) => self.ask(name, key),
            (Lookup::Check { name, key }, answer) => {
                let vow = self.peers.get_mut(&key).and_then(|peer| peer.request.take());
                let is_theirs = matches!(answer, LookupAnswer::Known(owner) if owner == key);
                self.answer_knock(key, &name, is_theirs);
                if vow.is_none() || !is_theirs || self.book.friend(&key).is_some() || self.book.is_full() {
                    return;
                }
                self.book.write(FriendEntry {
                    name,
                    key,
                    tie: FriendTie::Asks,
                    vow,
                });
                self.change_book();
            }
        }
    }

    /// Asks another player to be a friend, or agrees to it.
    pub(super) fn befriend(&mut self, name: PlayerName) {
        if name.folded() == self.own.name.folded() {
            self.refuse(Refusal::OwnName);
            return;
        }
        match self.book.named(&name).map(|friend| (friend.key, friend.tie)) {
            Some((key, FriendTie::Asks)) => self.answer_request(key),
            Some((_, FriendTie::Friend | FriendTie::Asked)) => {}
            None => self.lookups.push(Lookup::Find(name)),
        }
    }

    /// Becomes the friend of a player who has asked for it.
    fn answer_request(&mut self, key: PublicKey) {
        let vow = self.own.key.vow(&key);
        self.write_tie(key, FriendTie::Friend, None);
        // What the player does means nothing for the other one before.
        self.tell_friend(key, FriendMessage::Befriend(vow));
        self.greet_friend(key);
    }

    /// Asks a player to be a friend, who learns it as soon as their computer is there.
    fn ask(&mut self, name: PlayerName, key: PublicKey) {
        if key == self.own.id {
            self.refuse(Refusal::OwnName);
            return;
        }
        match self.book.tie(&key) {
            Some(FriendTie::Asks) => self.answer_request(key),
            Some(FriendTie::Friend | FriendTie::Asked) => {}
            None if self.book.is_full() => self.refuse(Refusal::FullList),
            None => {
                self.book.write(FriendEntry {
                    name,
                    key,
                    tie: FriendTie::Asked,
                    vow: None,
                });
                self.change_book();
                let vow = self.own.key.vow(&key);
                self.tell_friend(key, FriendMessage::Befriend(vow));
                // They may have asked for it meanwhile.
                let request = self.peers.get_mut(&key).and_then(|peer| peer.request.take());
                if request.is_some() {
                    self.agree(key, request);
                }
            }
        }
    }

    /// Stops being the friend of another player.
    pub(super) fn unfriend(&mut self, name: &PlayerName) {
        let Some(key) = self.book.named(name).map(|friend| friend.key) else {
            return;
        };
        self.book.part(PartedPlayer {
            key,
            is_told: self.peers.contains_key(&key),
        });
        self.change_book();
        self.invitations.remove(&key);
        self.tell_friend(key, FriendMessage::Unfriend);
    }

    /// Asks a friend to come into the party of the player.
    pub(super) fn invite(&mut self, name: &PlayerName, now: Duration) {
        let Some(friend) = self.friend_there(name) else {
            self.refuse(Refusal::Offline);
            return;
        };
        if self.is_together(&friend) {
            return;
        }
        if self.duel.is_some() || self.party().is_full() {
            self.refuse(Refusal::FullParty);
            return;
        }
        self.welcome_back(friend, now);
        self.tell_friend(friend, FriendMessage::Invite);
    }

    /// Does not go into the party of a friend.
    pub(super) fn decline(&mut self, name: &PlayerName) {
        if let Some(friend) = self.book.named(name) {
            self.invitations.remove(&friend.key);
            self.are_friends_stale = true;
        }
    }

    /// Uses what another player says, those who are no friends only asking for it.
    pub(super) fn hear_friend(&mut self, peer: PublicKey, message: FriendMessage, now: Duration) {
        let tie = self.book.tie(&peer);
        let is_friend = tie == Some(FriendTie::Friend);
        match message {
            FriendMessage::Befriend(vow) if peer.has_vowed(&self.own.id, &vow) => match tie {
                Some(FriendTie::Asked) => self.agree(peer, Some(vow)),
                Some(tie) => self.write_tie(peer, tie, Some(vow)),
                None => self.hear_request(peer, Some(vow)),
            },
            FriendMessage::Unfriend => {
                self.invitations.remove(&peer);
                if self.book.forget(&peer).is_some() {
                    self.change_book();
                }
                if let Some(peer) = self.peers.get_mut(&peer) {
                    (peer.presence, peer.request) = (None, None);
                }
            }
            FriendMessage::Does(presence) if is_friend => self.see(peer, presence),
            FriendMessage::Invite if is_friend => {
                if !self.is_together(&peer) {
                    self.invitations.insert(peer);
                    self.are_friends_stale = true;
                }
            }
            FriendMessage::Knock(knock) => self.hear_knock(peer, *knock, now),
            FriendMessage::Door(host) => self.go_to_door(peer, host),
            FriendMessage::Shut(refusal) => self.hear_shut(peer, refusal),
            // What was on its way when somebody stopped being a friend.
            FriendMessage::Befriend(_) | FriendMessage::Does(_) | FriendMessage::Invite => {}
        }
    }

    /// Remembers what a friend does.
    fn see(&mut self, friend: PublicKey, presence: Presence) {
        if let Some(peer) = self.peers.get_mut(&friend) {
            peer.presence = Some(presence);
            self.are_friends_stale = true;
        }
    }

    /// Remembers what the player does, and shows it.
    pub(super) fn occupy(&mut self, occupation: Occupation, now: Duration) {
        let is_ready = occupation.is_ready;
        let changes = is_ready != self.own.occupation.is_ready;
        self.own.occupation = occupation;
        if changes {
            self.tell_keeper(GuestMessage::Ready(is_ready), now);
        }
    }

    /// What the friends are told.
    pub(super) fn presence(&self) -> Presence {
        Presence {
            activity: self.own.occupation.activity.clone(),
            party: self.party().members.len(),
        }
    }

    pub(super) fn is_friend(&self, peer: &PublicKey) -> bool {
        self.book.tie(peer) == Some(FriendTie::Friend)
    }

    /// A friend who is online.
    pub(super) fn friend_there(&self, name: &PlayerName) -> Option<PublicKey> {
        let key = self.book.named(name)?.key;
        let is_there = self.is_friend(&key) && self.peers.get(&key)?.presence.is_some();
        is_there.then_some(key)
    }

    /// The friends whose computers are there.
    pub(super) fn friends_there(&self) -> Vec<PublicKey> {
        let peers = self.peers.keys();
        peers.filter(|peer| self.is_friend(peer)).copied().collect()
    }

    /// Whether a friend is in the party of the player.
    pub(super) fn is_together(&self, friend: &PublicKey) -> bool {
        self.party().members.iter().any(|member| member.key == *friend)
    }

    /// Everybody in the list of the player.
    pub(super) fn friends(&self) -> Vec<FriendState> {
        let party = self.party();
        let friends = self.book.friends().map(|friend| {
            let peer = self.peers.get(&friend.key);
            let presence = peer.and_then(|peer| peer.presence.as_ref());
            let presence = presence.filter(|_| friend.tie == FriendTie::Friend);
            FriendState {
                name: friend.name.clone(),
                tie: friend.tie,
                has_invited: self.invitations.contains(&friend.key),
                presence: presence.map(|presence| FriendPresence {
                    activity: presence.activity.clone(),
                    party: presence.party,
                    is_together: party.members.iter().any(|member| member.key == friend.key),
                }),
            }
        });
        friends.collect()
    }
}
