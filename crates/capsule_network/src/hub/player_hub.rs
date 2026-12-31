use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;
use tracing::debug;

use super::allowance::AllowanceRule;
use super::duel::Duel;
use super::guest::Guest;
use super::hosted_party::HostedParty;
use super::house::House;
use super::pace::Pace;
use super::peer::Peer;
use super::stay::Stay;
use super::{Errand, Letter, Lookup, OwnPlayer, PeerFault, PlayerOrder};
use crate::account::PublicKey;
use crate::friend::{FriendBook, FriendTie};
use crate::game::RunningGame;
use crate::link::LinkNews;
use crate::message::{FriendMessage, Greeting, GuestMessage, PeerMessage, Presence, Refusal};
use crate::party::PartyState;
use crate::service::{PlayerRequest, PrizeRequest};

mod duelling;
mod friendship;
mod hosting;
mod housing;
mod playing;
mod showing;
mod visiting;

#[cfg(test)]
mod tests;

/// Longest time a computer stays whose player is nothing for this one.
const VISIT_TIME: Duration = Duration::from_secs(20);

/// What a player who is online knows of the others and tells them.
#[derive(Debug)]
pub struct PlayerHub {
    own: OwnPlayer,
    book: FriendBook,
    /// Whether the book has changed since it was written.
    is_book_new: bool,
    /// The computers that are there, by their players.
    peers: BTreeMap<PublicKey, Peer>,
    /// The server that keeps the parties, if there is one.
    house: Option<House>,
    /// The friends who want the player in their party.
    invitations: BTreeSet<PublicKey>,
    stay: Stay,
    errand: Option<Errand>,
    /// The battle that the server has given.
    duel: Option<Duel>,
    /// The game that is played with others.
    game: Option<RunningGame>,
    /// What wakes whoever follows the hub when the game asks for something.
    call: Arc<Notify>,
    lookups: Vec<Lookup>,
    /// What the server is to be asked or told.
    requests: Vec<PlayerRequest>,
    /// The prizes whose files the server is asked for.
    fetches: Vec<PrizeRequest>,
    letters: Vec<Letter>,
    news: Vec<LinkNews>,
    /// What the friends have been told of what the player does.
    told: Option<Presence>,
    are_friends_stale: bool,
    is_party_stale: bool,
    /// When whoever keeps the party is told what the player shows.
    notes: Pace,
    /// When the server is asked which parties everybody may come into.
    searches: Pace,
    /// Whether everybody may come into the party that the server is about to keep.
    is_next_public: bool,
}

impl PlayerHub {
    /// A player who is alone and has some friends, `house` being what the server that keeps the parties is known by.
    pub fn new(own: OwnPlayer, book: FriendBook, house: Option<PublicKey>, call: Arc<Notify>) -> Self {
        let stay = Stay::Own(Box::new(own_party(&own)));
        Self {
            news: vec![LinkNews::SignedIn(own.name.clone())],
            own,
            book,
            is_book_new: true,
            peers: BTreeMap::new(),
            house: house.map(House::new),
            invitations: BTreeSet::new(),
            stay,
            errand: None,
            duel: None,
            game: None,
            call,
            lookups: Vec::new(),
            requests: Vec::new(),
            fetches: Vec::new(),
            letters: Vec::new(),
            told: None,
            are_friends_stale: true,
            is_party_stale: true,
            notes: Pace::new(showing::NOTE_TIME),
            searches: Pace::new(showing::SEARCH_TIME),
            is_next_public: false,
        }
    }

    /// What this computer says first to another one.
    #[must_use]
    pub fn greeting(&self, peer: &PublicKey) -> PeerMessage {
        let friend = self.book.friend(peer);
        let tie = friend.map(|friend| friend.tie);
        let gives = matches!(tie, Some(FriendTie::Friend | FriendTie::Asked));
        PeerMessage::Greeting(Box::new(Greeting {
            name: self.own.name.clone(),
            tie,
            vow: gives.then(|| self.own.key.vow(peer)),
            given: friend.and_then(|friend| friend.vow),
        }))
    }

    /// Uses what another computer says.
    ///
    /// # Errors
    /// Fails when it does not talk as the game does.
    pub fn hear(&mut self, peer: PublicKey, message: PeerMessage, now: Duration) -> Result<(), PeerFault> {
        if self.is_house(&peer) {
            return self.hear_house(peer, message);
        }
        let Some(known) = self.peers.get_mut(&peer) else {
            let PeerMessage::Greeting(greeting) = message else {
                return Err(PeerFault::OutOfPlace);
            };
            self.meet(peer, *greeting, now);
            return Ok(());
        };
        // Whoever keeps the party passes what everybody there says.
        let is_host = matches!(&self.stay, Stay::With { host, .. } if *host == peer);
        if !is_host && !known.talk.spend(AllowanceRule::TALK, now) {
            return Err(PeerFault::Talkative);
        }
        match message {
            PeerMessage::Greeting(_) => Err(PeerFault::OutOfPlace),
            PeerMessage::Friend(message) => {
                self.hear_friend(peer, message, now);
                Ok(())
            }
            PeerMessage::Guest(message) => self.hear_guest(peer, message, now),
            PeerMessage::Host(message) => self.hear_host(peer, message),
        }
    }

    /// Whether another computer has told who it is.
    #[must_use]
    pub fn knows(&self, peer: &PublicKey) -> bool {
        self.peers.contains_key(peer)
            || self
                .house
                .is_some_and(|house| house.is_there && house.key == *peer)
    }

    /// Follows a computer that is not there any more.
    pub fn lose(&mut self, peer: &PublicKey, now: Duration) {
        if !self.knows(peer) {
            return;
        }
        self.peers.remove(peer);
        if let Some(house) = self.house.as_mut().filter(|house| house.key == *peer) {
            *house = House::new(house.key);
            self.news.push(LinkNews::Parties(None));
        }
        self.invitations.remove(peer);
        self.are_friends_stale = true;
        self.lose_guest(peer);
        if matches!(&self.stay, Stay::With { host, .. } if host == peer) {
            self.come_home();
        }
        if self.errand.is_some_and(|errand| errand.door() == *peer) {
            self.give_up(Refusal::Offline);
        }
        debug!(%peer, ?now, "a computer is not there any more");
    }

    /// Remembers how long a message takes to come to another computer and back.
    pub fn measure(&mut self, peer: &PublicKey, round_trip: Duration) {
        if let Some(peer) = self.peers.get_mut(peer) {
            peer.round_trip = round_trip;
        }
    }

    /// Does what the player asks.
    pub fn obey(&mut self, order: PlayerOrder, now: Duration) {
        match order {
            PlayerOrder::Befriend(name) => self.befriend(name),
            PlayerOrder::Unfriend(name) => self.unfriend(&name),
            PlayerOrder::Invite(name) => self.invite(&name, now),
            PlayerOrder::Decline(name) => self.decline(&name),
            PlayerOrder::Join(name) => self.join(&name, now),
            PlayerOrder::UsePass(pass) => self.use_pass(pass, now),
            PlayerOrder::ShowNote(note) => self.show_note(note),
            PlayerOrder::ShowParty(is_public) => self.show_party(is_public),
            PlayerOrder::AskParties => self.searches.ask(),
            PlayerOrder::Expel(name) => self.expel(&name, now),
            PlayerOrder::LeaveParty => self.leave_party(),
            PlayerOrder::Occupy(occupation) => self.occupy(occupation, now),
            PlayerOrder::Start => self.tell_keeper(GuestMessage::Start, now),
            PlayerOrder::Enter(wants) => self.tell_keeper(GuestMessage::Enter(wants), now),
            PlayerOrder::Meet(contest) => self.meet_opponent(*contest, now),
            PlayerOrder::Request(request) => self.requests.push(request),
            PlayerOrder::Fetch(request) => self.fetches.push(request),
        }
    }

    /// Gives up what takes too long.
    pub fn follow_time(&mut self, now: Duration) {
        if self.errand.is_some_and(|errand| now > errand.until) {
            self.give_up(Refusal::Offline);
        }
        self.follow_shown(now);
        if let Stay::Own(party) = &mut self.stay {
            party.follow_time(now);
        }
        self.follow_duel(now);
        self.ask_house();
    }

    /// The players whose computers this one looks for.
    #[must_use]
    pub fn sought(&self) -> Vec<PublicKey> {
        let friends = self.book.friends().filter(|friend| {
            // Whoever has asked comes by themselves.
            friend.tie != FriendTie::Asks
        });
        let doors = self.errand.iter().map(Errand::door);
        let house = self.house.iter().map(|house| house.key);
        let sought = house.chain(friends.map(|friend| friend.key)).chain(doors);
        sought.filter(|key| !self.knows(key)).collect()
    }

    /// Whether the player waits for another computer to be there.
    #[must_use]
    pub fn is_urgent(&self, peer: &PublicKey) -> bool {
        self.errand.is_some_and(|errand| errand.door() == *peer)
    }

    /// Those who are nothing for the player and have been there for too long.
    #[must_use]
    pub fn outstayed(&self, now: Duration) -> Vec<PublicKey> {
        let peers = self.peers.iter();
        let peers =
            peers.filter(|(id, peer)| now.saturating_sub(peer.came_at) > VISIT_TIME && !self.needs(id));
        peers.map(|(id, _)| *id).collect()
    }

    /// Whether another player is something for the player.
    fn needs(&self, id: &PublicKey) -> bool {
        let is_in_party = match &self.stay {
            Stay::Own(party) => party.is_about(id),
            Stay::With { host, .. } => host == id,
        };
        is_in_party || self.book.friend(id).is_some() || self.is_urgent(id)
    }

    /// Takes what the server is to be asked or told.
    pub fn take_requests(&mut self) -> Vec<PlayerRequest> {
        mem::take(&mut self.requests)
    }

    /// Takes the prizes whose files the server is asked for.
    pub fn take_fetches(&mut self) -> Vec<PrizeRequest> {
        mem::take(&mut self.fetches)
    }

    /// Takes what has to be asked to whoever keeps the names.
    pub fn take_lookups(&mut self) -> Vec<Lookup> {
        mem::take(&mut self.lookups)
    }

    /// Takes the friends of the player when they are not the same as the last time.
    pub fn take_book(&mut self) -> Option<&FriendBook> {
        mem::take(&mut self.is_book_new).then_some(&self.book)
    }

    /// Takes what the others are to be told.
    pub fn take_letters(&mut self) -> Vec<Letter> {
        self.settle();
        mem::take(&mut self.letters)
    }

    /// Takes what the player is to be told.
    pub fn take_news(&mut self) -> Vec<LinkNews> {
        self.settle();
        mem::take(&mut self.news)
    }

    /// Tells what has changed since the last time.
    fn settle(&mut self) {
        if let Stay::Own(party) = &mut self.stay {
            let mut letters = Vec::new();
            party.tell_changes(&mut letters);
            self.pass_all(letters);
        }
        if mem::take(&mut self.is_party_stale) {
            self.are_friends_stale = true;
            self.tell_party();
        }
        let presence = self.presence();
        if self.told.as_ref() != Some(&presence) {
            for friend in self.friends_there() {
                self.tell_friend(friend, FriendMessage::Does(presence.clone()));
            }
            self.told = Some(presence);
        }
        if mem::take(&mut self.are_friends_stale) {
            self.news.push(LinkNews::Friends(self.friends()));
        }
    }

    /// The party as the player sees it.
    fn party(&self) -> PartyState {
        let mut party = match &self.stay {
            Stay::Own(party) => party.state(),
            Stay::With { party, .. } => party.clone(),
        };
        // Nobody else comes into a duel.
        if self.duel.is_some() {
            (party.pass, party.public_pass) = (None, None);
        }
        party
    }

    /// The computer that keeps the party.
    const fn host(&self) -> &PublicKey {
        match &self.stay {
            Stay::Own(_) => &self.own.id,
            Stay::With { host, .. } => host,
        }
    }

    fn tell_friend(&mut self, friend: PublicKey, message: FriendMessage) {
        if self.knows(&friend) {
            self.letters.push((friend, PeerMessage::Friend(message)));
        }
    }

    /// Stops going into a party, which a duel tries again by itself.
    fn give_up(&mut self, refusal: Refusal) {
        self.errand = None;
        if self.duel.is_none() {
            self.refuse(refusal);
        }
    }

    /// Tells the player that something cannot be done.
    fn refuse(&mut self, refusal: Refusal) {
        self.news.push(LinkNews::Refused(refusal));
    }
}

/// The party of a player who is alone, which their computer keeps.
fn own_party(own: &OwnPlayer) -> HostedParty {
    let first = Guest {
        id: own.id,
        name: own.name.clone(),
        is_ready: own.occupation.is_ready,
        note: own.note.clone(),
        trip: None,
        seat: None,
    };
    HostedParty::alone(own.id, first, own.fingerprint.clone())
}
