//! Rooms whose computers talk through a network that loses some of what is said.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::time::Instant;

use fastrand::Rng;
use tokio::sync::Notify;

use super::*;
use crate::exchange::InputFrame;
use crate::game::{GameLink, GameNews, ObeyedOrders, RunningGame};
use crate::lockstep::{InputDelay, Lockstep, PlacePlay};
use crate::message::{GuestMessage, PeerUpdate, written};

/// Time between two ticks.
const TICK: Duration = Duration::from_micros(16_667);
const TICK_RATE: u32 = 60;
/// Ticks that an update takes to go from one computer to another.
const TRIP: usize = 3;
/// Ticks between two moments that the game can be taken up from.
const PAST_TICKS: u32 = 200;
/// Most ticks that somebody who comes late plays again at once.
const REPLAYED_TICKS: u32 = 20;

/// The computer of somebody, which plays as the lockstep makes it play.
struct TestedComputer {
    running: RunningGame,
    link: GameLink,
    lockstep: Option<Lockstep>,
    /// Inputs given.
    given: u32,
    /// Whether everything that was played before has come.
    is_told: bool,
    /// Whether the computer plays with the others or has asked for it.
    has_arrived: bool,
    /// What sums up everything that has been played.
    state: u64,
}

/// Computers that play a game together.
struct TestedRoom {
    room: HostRoom,
    computers: BTreeMap<usize, TestedComputer>,
    /// The updates on their way, those that come first being the first.
    told: VecDeque<Vec<(PublicKey, HostUpdate)>>,
    said: VecDeque<Vec<(usize, GuestUpdate)>>,
    chance: Rng,
    /// Share of the updates that are lost.
    loss: f64,
    now: Duration,
    /// Bytes that one of the computers has been told.
    bytes: usize,
    /// The state of the game after each tick.
    states: BTreeMap<u32, u64>,
}

fn id(place: usize) -> PublicKey {
    PublicKey::new([u8::try_from(place).expect("a small number"); PublicKey::BYTES])
}

fn player_name(place: usize) -> PlayerName {
    format!("Player{place}").parse().expect("a name")
}

fn data(state: u64) -> SharedData {
    SharedData::pack(&state.to_le_bytes()).expect("a few bytes")
}

/// What a computer plays with one of its inputs, which takes as much room as in the game.
fn frame(place: usize, input: u32) -> InputFrame {
    let mut bytes = vec![u8::try_from(place).expect("a small number"); 4];
    bytes.extend(input.to_le_bytes());
    InputFrame::try_from(bytes).expect("a tick")
}

impl TestedComputer {
    fn listen(&mut self) {
        while let Some(news) = self.link.poll().expect("the others") {
            let own = self.link.place();
            let delay = InputDelay::new(TICK * u32::try_from(TRIP).expect("a few ticks") * 2, TICK_RATE);
            let mut lockstep = self.lockstep.as_mut();
            match news {
                GameNews::Starting { .. } => {
                    let places = self.link.players().iter().map(|player| player.place);
                    let others = places.filter(|place| *place != own);
                    self.lockstep = Some(Lockstep::new(own, others, delay));
                    self.has_arrived = true;
                }
                GameNews::Past { past, .. } => {
                    self.lockstep = Some(Lockstep::taken_up(own, &past, delay));
                    let state = past.data.unpack().expect("a state");
                    self.state = u64::from_le_bytes(state.try_into().expect("a number"));
                }
                GameNews::PastTold => self.is_told = true,
                GameNews::Entered { place, tick, .. } => {
                    lockstep.expect("a game").enter(place, tick);
                }
                GameNews::Played { place, frames } => {
                    lockstep.as_mut().expect("a game").receive(place, frames);
                }
                GameNews::Left { place, ticks } => lockstep.expect("a game").leave(place, ticks),
                GameNews::Brought { .. } => {}
                news => panic!("{news:?}"),
            }
        }
    }

    /// Plays what can be played at a moment, whose states have to be those of the others.
    fn play(&mut self, now: Instant, states: &mut BTreeMap<u32, u64>) {
        let own = self.link.place();
        let Some(lockstep) = &mut self.lockstep else {
            return;
        };
        let ticks = if self.has_arrived { 1 } else { REPLAYED_TICKS };
        for _ in 0..ticks {
            while lockstep.wants_own() {
                let frame = frame(own.index(), self.given);
                self.given += 1;
                self.link.play(frame.clone());
                lockstep.give_own(frame);
            }
            let Some(played) = lockstep.advance(now) else {
                break;
            };
            let mut state = DefaultHasher::new();
            self.state.hash(&mut state);
            for (place, play) in played {
                match play {
                    PlacePlay::Frame(frame) => (place, frame.as_bytes()).hash(&mut state),
                    PlacePlay::Quiet => place.hash(&mut state),
                    PlacePlay::Gone => {}
                }
            }
            self.state = state.finish();
            let expected = states.entry(lockstep.tick()).or_insert(self.state);
            assert_eq!(*expected, self.state, "tick {} of {own:?}", lockstep.tick());
            if own == RoomPlace::HOST && lockstep.tick() % PAST_TICKS == 0 {
                self.link.keep(GamePast {
                    data: data(self.state),
                    tick: lockstep.tick(),
                    seats: 16,
                    places: lockstep.past(),
                });
            }
        }
        if self.is_told && !self.has_arrived && lockstep.known() < REPLAYED_TICKS {
            self.has_arrived = true;
            self.link.arrive();
        }
    }

    fn tick(&self) -> u32 {
        self.lockstep.as_ref().map_or(0, Lockstep::tick)
    }
}

impl TestedRoom {
    /// A game that some computers are about to start.
    fn new(count: usize, loss: f64) -> Self {
        let players = RoomPlace::all().take(count).map(|place| {
            let name = player_name(place.index());
            (id(place.index()), RoomPlayer { place, name })
        });
        let mut letters = Vec::new();
        let game = GameNumber::default().next();
        let room = HostRoom::open(game, players, Duration::ZERO, &mut letters);
        let mut tested = Self {
            room,
            computers: BTreeMap::new(),
            told: VecDeque::from(vec![Vec::new(); TRIP]),
            said: VecDeque::from(vec![Vec::new(); TRIP]),
            chance: Rng::with_seed(9),
            loss,
            now: Duration::from_secs(1),
            bytes: 0,
            states: BTreeMap::new(),
        };
        tested.pass(letters);
        tested
    }

    /// Gives some letters to those they are for, who are named after what they are known by.
    fn pass(&mut self, letters: Vec<Letter>) {
        for (player, message) in letters {
            let own = (0..usize::from(u8::MAX)).find(|own| id(*own) == player);
            self.tell(own.expect("a player"), message);
        }
    }

    fn tell(&mut self, own: usize, message: HostMessage) {
        if let HostMessage::Gathering { game, place, players } = message {
            let (link, side) = GameLink::open(place, players, Notify::new().into());
            link.bring(data(0));
            let computer = TestedComputer {
                running: RunningGame::new(game, side),
                link,
                lockstep: None,
                given: 0,
                is_told: false,
                has_arrived: false,
                state: 0,
            };
            self.computers.insert(own, computer);
            return;
        }
        let Some(computer) = self.computers.get_mut(&own) else {
            return;
        };
        let running = &mut computer.running;
        match message {
            HostMessage::Starting { trip } => running.tell(GameNews::Starting { trip }),
            HostMessage::Brought { place, data } => running.tell(GameNews::Brought { place, data }),
            HostMessage::Left { place, ticks } => running.tell(GameNews::Left { place, ticks }),
            HostMessage::Past {
                past,
                entrances,
                trip,
            } => running.take_up(*past, entrances, trip),
            HostMessage::PastTold => running.know_past(),
            HostMessage::Log { place, log } => running.read_log(place, &log).expect("a log"),
            HostMessage::Entered { place, name, tick } => {
                running.enter(place);
                running.tell(GameNews::Entered { place, name, tick });
            }
            message => panic!("{message:?}"),
        }
    }

    /// Lets everything go on for some ticks.
    fn go_on(&mut self, ticks: u32) {
        let start = Instant::now();
        for _ in 0..ticks {
            self.now += TICK;
            let mut said = Vec::new();
            let mut letters = Vec::new();
            for (own, computer) in &mut self.computers {
                computer.listen();
                computer.play(start + self.now, &mut self.states);
                let ObeyedOrders { messages, .. } = computer.running.obey().expect("some patience");
                let place = computer.link.place();
                for message in messages {
                    let heard = match message {
                        GuestMessage::Bring { data, .. } => self.room.bring(place, data, &mut letters),
                        GuestMessage::Arrive(_) => self.room.arrive(place, &mut letters),
                        GuestMessage::Keep { past, .. } => {
                            self.room.keep(place, *past);
                            Ok(())
                        }
                        message => panic!("{message:?}"),
                    };
                    heard.expect("something that has a meaning");
                }
                said.extend(computer.running.update(self.now).map(|update| (*own, update)));
            }
            self.said.push_back(said);
            for (own, update) in self.said.pop_front().unwrap_or_default() {
                if let Some(computer) = self.computers.get(&own)
                    && self.chance.f64() >= self.loss
                {
                    let heard = self.room.receive(computer.link.place(), update);
                    heard.expect("somebody who waits for the others");
                }
            }
            self.room.follow_start(Duration::ZERO, &mut letters);
            self.room.seat_awaiting(&mut letters);
            self.room.follow_arrivals(self.now, Duration::ZERO, &mut letters);
            self.told.push_back(self.room.updates(self.now));
            for (player, update) in self.told.pop_front().unwrap_or_default() {
                let update = PeerUpdate::Host(update);
                let length = written(&update).expect("an update that goes in a packet").len();
                let own = (0..usize::from(u8::MAX)).find(|own| id(*own) == player);
                let own = own.expect("a player");
                self.bytes += if own == 1 { length } else { 0 };
                if let (PeerUpdate::Host(update), Some(computer)) = (update, self.computers.get_mut(&own))
                    && self.chance.f64() >= self.loss
                {
                    computer.running.receive(update);
                }
            }
            self.pass(letters);
        }
    }

    /// The ticks that the computers have played.
    fn ticks(&self) -> Vec<u32> {
        self.computers.values().map(TestedComputer::tick).collect()
    }

    /// Lets somebody go.
    fn leave(&mut self, own: usize) {
        let computer = self.computers.remove(&own).expect("a computer");
        let mut letters = Vec::new();
        assert!(self.room.leave(computer.link.place(), &mut letters));
        self.pass(letters);
    }
}

#[test]
fn sixteen_computers_play_together_although_much_is_lost() {
    for loss in [0.0, 0.02] {
        let mut tested = TestedRoom::new(16, loss);
        tested.go_on(1200);
        let ticks = tested.ticks();
        assert_eq!(ticks.len(), 16);
        let slowest = ticks.into_iter().min().expect("a computer");
        // Hardly any tick is waited for.
        assert!(slowest > 1050, "{slowest} ticks with {loss} lost");
        let rate = tested.bytes * 60 / 1200;
        assert!(rate < 32_000, "{rate} bytes in a second");
    }
}

#[test]
fn somebody_comes_into_a_game_that_goes_on() {
    let mut tested = TestedRoom::new(3, 0.01);
    assert!(!tested.room.is_open());
    tested.go_on(150);
    // The first moment it can be taken up from may be a little before what everybody has.
    let mut members = tested.room.members.values();
    assert!(members.all(|member| member.book.kept() > 100));
    // The game has not told yet where it can be taken up.
    tested.room.ask(id(5), &player_name(5), true);
    tested.go_on(30);
    assert!(!tested.computers.contains_key(&5));
    tested.go_on(300);
    let late = &tested.computers[&5];
    assert_eq!(late.link.place().index(), 3);
    assert!(late.has_arrived && late.given > 10);
    assert!(tested.room.players().any(|player| player == id(5)));
    // Somebody else comes between two moments the game can be taken up from, and learns that the one before has come.
    tested.room.ask(id(6), &player_name(6), true);
    tested.go_on(100);
    assert!(tested.computers[&6].given > 10);
    let ticks = tested.ticks();
    let most = ticks.iter().max().expect("a computer");
    assert!(ticks.iter().all(|tick| most - tick < 20), "{ticks:?}");
    assert!(*most > 560, "nobody waits for those who come");
}

#[test]
fn the_place_of_somebody_who_has_left_is_given_again_later() {
    let mut tested = TestedRoom::new(16, 0.01);
    tested.go_on(250);
    tested.leave(4);
    tested.room.ask(id(4), &player_name(4), true);
    tested.go_on(100);
    // What they have played is still needed by whoever takes the game up.
    assert!(!tested.computers.contains_key(&4));
    tested.go_on(400);
    let late = &tested.computers[&4];
    assert_eq!(late.link.place().index(), 4);
    assert!(late.given > 10);
    // Nobody else fits.
    tested.room.ask(id(20), &player_name(20), true);
    tested.go_on(300);
    assert!(!tested.computers.contains_key(&20) && !tested.room.is_open());
    tested.leave(7);
    tested.room.ask(id(20), &player_name(20), false);
    tested.go_on(300);
    assert!(!tested.computers.contains_key(&20) && tested.room.is_open());
}

#[test]
fn whoever_was_coming_does_not_stay_alone() {
    let mut tested = TestedRoom::new(2, 0.0);
    tested.go_on(250);
    tested.room.ask(id(5), &player_name(5), true);
    let mut letters = Vec::new();
    assert_eq!(tested.room.seat_awaiting(&mut letters).len(), 1);
    letters.clear();
    let places: Vec<_> = RoomPlace::all().take(3).collect();
    assert!(tested.room.leave(places[0], &mut letters));
    letters.clear();
    assert!(!tested.room.leave(places[1], &mut letters));
    assert_eq!(letters, [(id(5), HostMessage::Cancelled)]);
    // The others do not mind when somebody who was coming goes away.
    let mut tested = TestedRoom::new(2, 0.0);
    tested.go_on(250);
    tested.room.ask(id(5), &player_name(5), true);
    tested.go_on(2);
    tested.leave(5);
    tested.go_on(100);
    assert!(tested.ticks().into_iter().all(|tick| tick > 330));
}
