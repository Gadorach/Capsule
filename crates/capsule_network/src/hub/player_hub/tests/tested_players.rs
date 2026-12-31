use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use tokio::sync::Notify;

use crate::account::{AccountKey, PlayerName, PublicKey, Vow};
use crate::directory::NameRecord;
use crate::fingerprint::Fingerprint;
use crate::friend::{FriendBook, FriendState, Occupation};
use crate::game::{GameLink, GameNews, OthersLost};
use crate::hub::{Lookup, LookupAnswer, OwnPlayer, PartyHouse, PlayerHub, PlayerOrder};
use crate::link::LinkNews;
use crate::message::{PeerMessage, Refusal};
use crate::party::{MemberNote, MemberState, PartyState, PublicParty};

/// The players of the tests, in the order of their places.
pub const NAMES: [&str; 17] = [
    "Kou", "Mana", "Kakeru", "Sho", "Nekoda", "Ann", "Bill", "Chris", "Dan", "Emma", "Fred", "Grace", "Hugh",
    "Iris", "Jack", "Kate", "Leo",
];
/// Time between two ticks of a game.
pub const TICK: Duration = Duration::from_millis(16);
/// Time after which everything that is repeated is said again.
pub const LATER: Duration = Duration::from_secs(1);

/// What the server that keeps the parties is known by.
pub const HOUSE: PublicKey = PublicKey::new([7; PublicKey::BYTES]);

/// What proves who each of them is, which takes a while to make.
static KEYS: LazyLock<Vec<AccountKey>> = LazyLock::new(|| {
    let keys = NAMES.iter().map(|own| {
        let password = "a password".parse().expect("a password");
        AccountKey::new(&name(own), &password).expect("a key")
    });
    keys.collect()
});

/// A computer that is on, and what its player has been told last.
pub struct TestedPlayer {
    pub hub: PlayerHub,
    pub friends: Vec<FriendState>,
    pub party: PartyState,
    pub refusals: Vec<Refusal>,
    /// The parties that everybody may come into, as long as the server is there.
    pub parties: Option<Vec<PublicParty>>,
    /// The game that is there for the player.
    pub game: Option<GameLink>,
}

/// Players whose computers hear each other as soon as one of them looks for the other.
pub struct TestedPlayers {
    pub players: BTreeMap<usize, TestedPlayer>,
    /// What each computer has written of the friends of its player.
    pub books: BTreeMap<usize, FriendBook>,
    /// What the directory of the names tells, unless it does not answer.
    pub directory: Option<BTreeMap<String, NameRecord>>,
    /// A player to whom the directory does not answer yet, and what they have asked.
    pub awaiting: Option<(usize, Vec<Lookup>)>,
    /// The server that keeps the parties, as long as it is there.
    pub house: Option<PartyHouse>,
    /// Whether the computers know a server.
    knows_house: bool,
    /// Whether what is repeated during a game comes.
    pub hears_updates: bool,
    pub now: Duration,
}

pub fn name(text: &str) -> PlayerName {
    text.parse().expect("a name")
}

/// The key of a player.
pub fn id(place: usize) -> PublicKey {
    KEYS[place].public()
}

pub fn fingerprint(content: u32) -> Fingerprint {
    Fingerprint {
        version: "0.1.0".parse().expect("a label"),
        sources: 1,
        disc: "1a2b3c4d".parse().expect("a label"),
        content,
    }
}

pub fn occupation(is_ready: bool) -> Occupation {
    Occupation {
        activity: if is_ready { "party" } else { "menus" }.parse().expect("a label"),
        is_ready,
    }
}

impl TestedPlayers {
    /// Nobody, but everybody has a name.
    pub fn new() -> Self {
        let records = NAMES.iter().enumerate().map(|(place, own)| {
            let record = NameRecord::next(id(place), None);
            (name(own).folded(), record)
        });
        Self {
            players: BTreeMap::new(),
            books: BTreeMap::new(),
            directory: Some(records.collect()),
            awaiting: None,
            house: None,
            knows_house: false,
            hears_updates: true,
            now: Duration::ZERO,
        }
    }

    /// Nobody, and a server that keeps the parties of those who come.
    pub fn with_house() -> Self {
        Self {
            house: Some(PartyHouse::new(HOUSE)),
            knows_house: true,
            ..Self::new()
        }
    }

    /// Players who are online, each one being the friend of all the others.
    pub fn of_friends(count: usize) -> Self {
        Self::new().befriended(count)
    }

    /// The first players come, each one being the friend of all the others.
    pub fn befriended(self, count: usize) -> Self {
        let mut tested = self;
        for place in 0..count {
            tested.come(place);
        }
        for own in 0..count {
            for other in 0..own {
                tested.make_friends(own, other);
            }
        }
        tested
    }

    /// Friends who are in the party of the first one, all of whom wait to play.
    pub fn party(count: usize) -> Self {
        Self::new().together(count)
    }

    /// The first players come and go into the party of the first one, all of whom wait to play.
    pub fn together(self, count: usize) -> Self {
        let mut tested = self.befriended(count);
        for place in 1..count {
            tested.obey(place, PlayerOrder::Join(name(NAMES[0])));
        }
        for place in 0..count {
            tested.obey(place, PlayerOrder::Occupy(occupation(true)));
        }
        tested
    }

    /// Friends who are about to play.
    pub fn gathered(count: usize) -> Self {
        Self::new().about_to_play(count)
    }

    /// The first players come and are about to play together.
    pub fn about_to_play(self, count: usize) -> Self {
        let mut tested = self.together(count);
        tested.obey(0, PlayerOrder::Start);
        tested
    }

    pub fn make_friends(&mut self, own: usize, other: usize) {
        self.obey(own, PlayerOrder::Befriend(name(NAMES[other])));
        self.obey(other, PlayerOrder::Befriend(name(NAMES[own])));
    }

    /// Turns the computer of a player on, with the friends it has written.
    pub fn come(&mut self, place: usize) {
        self.come_with(place, fingerprint(1));
    }

    /// Turns on a computer whose game is made of something.
    pub fn come_with(&mut self, place: usize, fingerprint: Fingerprint) {
        let own = OwnPlayer {
            name: name(NAMES[place]),
            key: KEYS[place].clone(),
            id: id(place),
            fingerprint,
            occupation: occupation(false),
            note: MemberNote::default(),
        };
        let book = self.books.get(&place).cloned().unwrap_or_default();
        let house = self.knows_house.then_some(HOUSE);
        let player = TestedPlayer {
            hub: PlayerHub::new(own, book, house, Arc::new(Notify::new())),
            friends: Vec::new(),
            party: PartyState::default(),
            refusals: Vec::new(),
            parties: None,
            game: None,
        };
        self.players.insert(place, player);
        self.settle();
    }

    /// Turns the computer of a player on, and gives what they sign to be the friend of another one.
    pub fn come_and_vow(&mut self, place: usize, friend: usize) -> Vow {
        self.come(place);
        KEYS[place].vow(&id(friend))
    }

    /// Turns the computer of a player off.
    pub fn go(&mut self, place: usize) {
        self.players.remove(&place);
        for player in self.players.values_mut() {
            player.hub.lose(&id(place), self.now);
        }
        if let Some(house) = &mut self.house {
            house.leave(&id(place));
        }
        self.settle();
    }

    /// Turns the server that keeps the parties off.
    pub fn stop_house(&mut self) {
        self.house = None;
        for player in self.players.values_mut() {
            player.hub.lose(&HOUSE, self.now);
        }
        self.settle();
    }

    pub fn player(&self, place: usize) -> &TestedPlayer {
        &self.players[&place]
    }

    fn player_mut(&mut self, place: usize) -> &mut TestedPlayer {
        self.players.get_mut(&place).expect("a player who is online")
    }

    /// Lets a player ask for something, a little later than what they did before.
    pub fn obey(&mut self, place: usize, order: PlayerOrder) {
        self.now += LATER;
        let now = self.now;
        self.player_mut(place).hub.obey(order, now);
        self.settle();
    }

    /// Lets some time go.
    pub fn wait(&mut self, time: Duration) {
        self.now += time;
        self.settle();
    }

    /// The last thing a player has been told not to be possible.
    pub fn refusal(&mut self, place: usize) -> Option<Refusal> {
        self.player_mut(place).refusals.pop()
    }

    /// The game of a player.
    pub fn game(&self, place: usize) -> &GameLink {
        self.player(place).game.as_ref().expect("a game")
    }

    /// What the game of a player has to be told, or nothing when the others are lost.
    pub fn heard(&self, place: usize) -> Result<Vec<GameNews>, OthersLost> {
        let game = self.game(place);
        let mut heard = Vec::new();
        while let Some(news) = game.poll()? {
            heard.push(news);
        }
        Ok(heard)
    }

    /// What a player sees of the party.
    pub fn members(&self, place: usize) -> Vec<(&str, MemberState)> {
        let members = self.player(place).party.members.iter();
        members
            .map(|member| (member.name.as_str(), member.state))
            .collect()
    }

    /// Another player as a player sees them in the list, if they are there.
    pub fn friend(&self, place: usize, friend: &str) -> Option<&FriendState> {
        let mut friends = self.player(place).friends.iter();
        friends.find(|other| other.name.as_str() == friend)
    }

    /// Passes everything that is said until nobody says anything.
    pub fn settle(&mut self) {
        while self.pass_once() {}
    }

    fn pass_once(&mut self) -> bool {
        let now = self.now;
        let mut has_passed = self.pass_from_house();
        for own in self.players.keys().copied().collect::<Vec<_>>() {
            let hub = &mut self.player_mut(own).hub;
            hub.follow_time(now);
            let sought = hub.sought();
            let lookups = hub.take_lookups();
            let updates = hub.play(now);
            let letters = hub.take_letters();
            let news = hub.take_news();
            if let Some(book) = hub.take_book().cloned() {
                self.books.insert(own, book);
            }
            has_passed |=
                !(lookups.is_empty() && updates.is_empty() && letters.is_empty() && news.is_empty());
            for key in sought {
                if let Some(house) = self.house.as_mut().filter(|_| key == HOUSE) {
                    house.enter(id(own), name(NAMES[own]));
                    let greeting = self.player(own).hub.greeting(&HOUSE);
                    self.tell_house(own, greeting);
                    has_passed = true;
                }
                if let Some(other) = self.place(&key) {
                    self.connect(own, other);
                    has_passed = true;
                }
            }
            match &mut self.awaiting {
                Some((place, awaited)) if *place == own => awaited.extend(lookups),
                _ => lookups.into_iter().for_each(|lookup| self.answer(own, lookup)),
            }
            for (peer, message) in letters {
                if let Some(other) = self.place(&peer) {
                    let heard = self.player_mut(other).hub.hear(id(own), message, now);
                    heard.expect("something that has a meaning");
                } else if peer == HOUSE {
                    self.tell_house(own, message);
                }
            }
            for (peer, update) in updates {
                if let Some(house) = self
                    .house
                    .as_mut()
                    .filter(|_| peer == HOUSE && self.hears_updates)
                {
                    let heard = house.follow(&id(own), update.clone());
                    heard.expect("something that has a meaning");
                }
                if let Some(other) = self.place(&peer).filter(|_| self.hears_updates) {
                    let heard = self.player_mut(other).hub.follow(&id(own), update);
                    heard.expect("something that has a meaning");
                }
            }
            for news in news {
                self.player_mut(own).learn(news);
            }
        }
        has_passed
    }

    /// Tells something to the server that keeps the parties, as long as it is there.
    fn tell_house(&mut self, own: usize, message: PeerMessage) {
        if let Some(house) = &mut self.house {
            let heard = house.hear(id(own), message, self.now);
            heard.expect("something that has a meaning");
        }
    }

    /// Passes what the server that keeps the parties says.
    fn pass_from_house(&mut self) -> bool {
        let now = self.now;
        let Some(house) = &mut self.house else {
            return false;
        };
        let updates = house.play(now);
        let letters = house.take_letters();
        let has_passed = !updates.is_empty() || !letters.is_empty();
        for (player, message) in letters {
            if let Some(own) = self.place(&player) {
                let heard = self.player_mut(own).hub.hear(HOUSE, message, now);
                heard.expect("something that has a meaning");
            }
        }
        for (player, update) in updates {
            if let Some(own) = self.place(&player).filter(|_| self.hears_updates) {
                let heard = self.player_mut(own).hub.follow(&HOUSE, update);
                heard.expect("something that has a meaning");
            }
        }
        has_passed
    }

    /// The place of a player whose computer is on.
    fn place(&self, key: &PublicKey) -> Option<usize> {
        self.players.keys().copied().find(|place| id(*place) == *key)
    }

    /// Lets two computers greet each other.
    fn connect(&mut self, own: usize, other: usize) {
        let now = self.now;
        let greetings = [(own, other), (other, own)].map(|(from, to)| {
            let greeting = self.player(from).hub.greeting(&id(to));
            (from, to, greeting)
        });
        for (from, to, greeting) in greetings {
            let heard = self.player_mut(to).hub.hear(id(from), greeting, now);
            heard.expect("a greeting");
        }
    }

    pub fn answer(&mut self, own: usize, lookup: Lookup) {
        let (Lookup::Find(asked) | Lookup::Check { name: asked, .. }) = &lookup;
        let answer = match &self.directory {
            Some(records) => match records.get(&asked.folded()) {
                Some(record) => LookupAnswer::Known(record.key),
                None => LookupAnswer::Unknown,
            },
            None => LookupAnswer::Silent,
        };
        self.player_mut(own).hub.learn_name(lookup, answer);
    }
}

impl TestedPlayer {
    fn learn(&mut self, news: LinkNews) {
        match news {
            LinkNews::Friends(friends) => self.friends = friends,
            LinkNews::Party(party) => self.party = party,
            LinkNews::Parties(parties) => self.parties = parties,
            LinkNews::Refused(refusal) => self.refusals.push(refusal),
            LinkNews::Gathering(game) => self.game = Some(game),
            LinkNews::SignedIn(_)
            | LinkNews::Ended(_)
            | LinkNews::Server(_)
            | LinkNews::Told(_)
            | LinkNews::Prize { .. } => {}
        }
    }
}
