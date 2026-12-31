use std::collections::BTreeMap;
use std::time::Instant;

use super::played_inputs::PlayedInputs;
use super::steady_delay::SteadyDelay;
use super::{InputDelay, PlacePlay};
use crate::exchange::InputFrame;
use crate::message::GamePast;
use crate::room::{PlacePast, RoomPlace};

/// Gives what everybody plays at each tick, once everybody has told it.
#[derive(Debug, Clone)]
pub struct Lockstep {
    own: RoomPlace,
    places: BTreeMap<RoomPlace, PlayedInputs>,
    /// Ticks for which what the computer plays is known, the first ones being quiet.
    given: u32,
    /// Ticks played.
    tick: u32,
    delay: SteadyDelay,
    /// When the next tick has been asked for in vain for the first time.
    waiting_since: Option<Instant>,
}

impl Lockstep {
    /// Starts with everybody who is there, the first delay being the same on every computer.
    pub fn new(own: RoomPlace, others: impl IntoIterator<Item = RoomPlace>, delay: InputDelay) -> Self {
        let quiet = delay.ticks();
        let places = others.into_iter().chain([own]);
        Self {
            own,
            places: places.map(|place| (place, PlayedInputs::new(quiet))).collect(),
            given: quiet,
            tick: 0,
            delay: SteadyDelay::new(delay),
            waiting_since: None,
        }
    }

    /// Takes a game up that others play, in which the computer only plays once it has come.
    pub fn taken_up(own: RoomPlace, past: &GamePast, delay: InputDelay) -> Self {
        let places = past.places.iter();
        Self {
            own,
            places: places
                .map(|(place, past)| (*place, PlayedInputs::since(*past)))
                .collect(),
            given: past.tick,
            tick: past.tick,
            delay: SteadyDelay::new(delay),
            waiting_since: None,
        }
    }

    /// What those who play have done by now, for somebody who takes the game up from here.
    #[must_use]
    pub fn past(&self) -> BTreeMap<RoomPlace, PlacePast> {
        let places = self.places.iter();
        places
            .filter_map(|(place, inputs)| Some((*place, inputs.past()?)))
            .collect()
    }

    /// Waits for the computer of a place too, after some ticks that everybody plays without it.
    pub fn enter(&mut self, place: RoomPlace, tick: u32) {
        let absent = tick.saturating_sub(self.tick);
        self.places.insert(place, PlayedInputs::coming(absent));
        if place == self.own {
            self.given = tick;
        }
    }

    /// The number of ticks that can be played without waiting for any of the others.
    #[must_use]
    pub fn known(&self) -> u32 {
        let others = self.places.iter().filter(|(place, _)| **place != self.own);
        others.map(|(_, inputs)| inputs.known()).min().unwrap_or(u32::MAX)
    }

    /// Ticks played.
    #[must_use]
    pub const fn tick(&self) -> u32 {
        self.tick
    }

    /// Whether the computer has to tell what it plays before the next tick.
    #[must_use]
    pub fn wants_own(&self) -> bool {
        self.places.contains_key(&self.own) && self.given <= self.tick + self.delay.ticks()
    }

    /// Adds what the computer plays, which goes to the others too.
    pub fn give_own(&mut self, frame: InputFrame) {
        self.given += 1;
        self.receive(self.own, [frame]);
    }

    /// Adds what the computer of a place plays next.
    pub fn receive(&mut self, place: RoomPlace, frames: impl IntoIterator<Item = InputFrame>) {
        if let Some(inputs) = self.places.get_mut(&place) {
            frames.into_iter().for_each(|frame| inputs.give(frame));
        }
    }

    /// Goes on without the computer of a place after a number of ticks it has given what it plays for.
    pub fn leave(&mut self, place: RoomPlace, ticks: u32) {
        if let Some(inputs) = self.places.get_mut(&place) {
            inputs.leave(Some(ticks));
        }
    }

    /// Goes on alone after what is known of the others.
    pub fn leave_others(&mut self) {
        let own = self.own;
        let others = self.places.iter_mut().filter(|(place, _)| **place != own);
        others.for_each(|(_, inputs)| inputs.leave(None));
    }

    /// Whether nobody else plays any more.
    #[must_use]
    pub fn is_alone(&self) -> bool {
        let mut others = self.places.iter().filter(|(place, _)| **place != self.own);
        others.all(|(_, inputs)| inputs.is_gone())
    }

    /// Those who have not told yet what they do at the next tick.
    pub fn awaited(&self) -> impl Iterator<Item = RoomPlace> {
        let late = self.places.iter().filter(|(_, inputs)| !inputs.is_ready());
        late.map(|(place, _)| *place)
    }

    /// Goes to the next tick and gives what everybody does during it, or nothing while somebody is awaited.
    pub fn advance(&mut self, now: Instant) -> Option<BTreeMap<RoomPlace, PlacePlay>> {
        if self.awaited().next().is_some() {
            self.waiting_since.get_or_insert(now);
            return None;
        }
        if let Some(since) = self.waiting_since.take() {
            self.delay.wait(now.saturating_duration_since(since));
        }
        self.tick += 1;
        self.delay.advance(self.known().saturating_sub(1));
        let played = self.places.iter_mut();
        Some(played.map(|(place, inputs)| (*place, inputs.advance())).collect())
    }

    /// The number of ticks between what the player does and the tick it is played at.
    #[must_use]
    pub const fn delay(&self) -> u32 {
        self.delay.ticks()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::message::SharedData;

    fn frame(value: u8) -> InputFrame {
        InputFrame::try_from(vec![value]).expect("a tick")
    }

    fn place(place: u8) -> RoomPlace {
        RoomPlace::try_from(place).expect("a place")
    }

    fn lockstep() -> Lockstep {
        let delay = InputDelay::new(Duration::ZERO, 60);
        assert_eq!(delay.ticks(), 2);
        Lockstep::new(place(0), [place(1)], delay)
    }

    #[test]
    fn a_tick_waits_for_everybody() {
        let mut lockstep = lockstep();
        for _ in 0..2 {
            assert!(lockstep.wants_own());
            lockstep.give_own(frame(1));
            assert!(!lockstep.wants_own());
            let played = lockstep.advance(Instant::now()).expect("a tick");
            assert!(played.values().all(|play| *play == PlacePlay::Quiet));
        }
        lockstep.give_own(frame(2));
        assert_eq!(lockstep.awaited().collect::<Vec<_>>(), [place(1)]);
        assert_eq!(lockstep.advance(Instant::now()), None);
        assert_eq!(lockstep.tick(), 2);
        lockstep.receive(place(1), [frame(7)]);
        let played = lockstep.advance(Instant::now()).expect("a tick");
        let expected = [
            (place(0), PlacePlay::Frame(frame(1))),
            (place(1), PlacePlay::Frame(frame(7))),
        ];
        assert_eq!(played, BTreeMap::from(expected));
    }

    #[test]
    fn everybody_goes_on_without_who_leaves_from_the_same_tick() {
        let mut lockstep = lockstep();
        lockstep.receive(place(1), [frame(7)]);
        // The second of the ticks it has given is still on its way.
        lockstep.leave(place(1), 2);
        let mut gone_at = None;
        for tick in 0..6 {
            lockstep.give_own(frame(1));
            if tick == 3 {
                assert_eq!(lockstep.advance(Instant::now()), None);
                lockstep.receive(place(1), [frame(8)]);
            }
            let played = lockstep.advance(Instant::now()).expect("a tick");
            if played[&place(1)] == PlacePlay::Gone {
                gone_at.get_or_insert(tick);
            }
        }
        assert_eq!(gone_at, Some(4));
        assert!(lockstep.is_alone());
    }

    #[test]
    fn whoever_comes_late_plays_the_same_ticks() {
        let mut first = lockstep();
        let mut third = None;
        let mut late: Vec<BTreeMap<_, _>> = Vec::new();
        for tick in 0..12_u8 {
            if tick == 5 {
                let past = GamePast {
                    data: SharedData::pack(&[]).expect("nothing"),
                    tick: first.tick(),
                    seats: 4,
                    places: first.past(),
                };
                assert_eq!(past.places[&place(1)], PlacePast { quiet: 0, given: 3 });
                let delay = InputDelay::new(Duration::ZERO, 60);
                let mut late = Lockstep::taken_up(place(2), &past, delay);
                // Two ticks of each of the others are given and not played yet.
                late.receive(place(0), [3, 4].map(frame));
                late.receive(place(1), [103, 104].map(frame));
                third = Some(late);
            }
            if tick == 6 {
                for lockstep in [Some(&mut first), third.as_mut()].into_iter().flatten() {
                    lockstep.enter(place(2), 9);
                }
                // Nobody who takes the game up from here plays for somebody who is still to come.
                assert!(!first.past().contains_key(&place(2)));
            }
            first.give_own(frame(tick));
            first.receive(place(1), [frame(tick + 100)]);
            if let Some(third) = &mut third {
                third.receive(place(0), [frame(tick)]);
                third.receive(place(1), [frame(tick + 100)]);
                while third.wants_own() {
                    third.give_own(frame(tick + 200));
                    first.receive(place(2), [frame(tick + 200)]);
                }
            }
            let played = first.advance(Instant::now()).expect("a tick");
            assert_eq!(
                played.get(&place(2)).is_some_and(|play| *play != PlacePlay::Gone),
                tick >= 9
            );
            late.extend(third.as_mut().map(|third| {
                let mut theirs = third.advance(Instant::now()).expect("a tick");
                theirs.entry(place(2)).or_insert(PlacePlay::Gone);
                theirs
            }));
            if let Some(theirs) = late.last() {
                let mut played = played;
                played.entry(place(2)).or_insert(PlacePlay::Gone);
                assert_eq!(*theirs, played, "tick {tick}");
            }
        }
        assert_eq!(first.past()[&place(2)], PlacePast { quiet: 0, given: 3 });
    }

    #[test]
    fn a_computer_that_often_waits_gives_what_it_plays_earlier() {
        let mut lockstep = lockstep();
        let (mut given, mut now) = (0, Instant::now());
        while lockstep.delay() == 2 {
            while lockstep.wants_own() {
                lockstep.give_own(frame(1));
                given += 1;
            }
            // The other one is always just too late.
            if lockstep.advance(now).is_none() {
                lockstep.receive(place(1), [frame(7)]);
                now += Duration::from_millis(1);
                lockstep.advance(now).expect("a tick");
            }
        }
        while lockstep.wants_own() {
            lockstep.give_own(frame(2));
            given += 1;
        }
        // The first two ticks play nothing, and the next one is still to come.
        assert_eq!(given, lockstep.tick() + 2);
        assert_eq!(lockstep.delay(), 3);
    }

    #[test]
    fn a_computer_goes_on_alone_once_it_hears_nobody() {
        let mut lockstep = lockstep();
        lockstep.receive(place(1), [frame(7)]);
        lockstep.leave_others();
        assert!(!lockstep.is_alone());
        for _ in 0..3 {
            lockstep.give_own(frame(1));
            let played = lockstep.advance(Instant::now()).expect("a tick");
            assert_ne!(played[&place(1)], PlacePlay::Gone);
        }
        assert!(lockstep.is_alone());
        lockstep.give_own(frame(1));
        assert_eq!(
            lockstep.advance(Instant::now()).expect("a tick")[&place(1)],
            PlacePlay::Gone
        );
    }
}
