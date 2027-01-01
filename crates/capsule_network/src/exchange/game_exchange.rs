use std::collections::BTreeMap;
use std::time::Duration;

use super::{InputBook, InputBookError, InputFrame, RunRequest};
use crate::message::{GamePast, GuestUpdate, HostUpdate, InputLog, InputLogError, PeerUpdate};
use crate::room::{GameNumber, RoomPlace};

/// Time after which what the computer that keeps the party has not said it had is sent again.
const REPEAT_TIME: Duration = Duration::from_millis(40);
/// Time after which it hears from the computer even when there is nothing new.
const LIVELY_TIME: Duration = Duration::from_millis(250);

/// What a computer has played and has not been told that the others had, and what it has of them.
#[derive(Debug, Default)]
pub struct GameExchange {
    own: InputBook,
    /// How many ticks of the computer the one that keeps the party has.
    given: u32,
    others: BTreeMap<RoomPlace, InputBook>,
    /// How many times somebody has come into the game.
    entrances: u32,
    /// Whether it has not been told what is new.
    is_ahead: bool,
    /// When it has been told something for the last time.
    told_at: Duration,
}

impl GameExchange {
    /// Adds what is played during the next tick.
    ///
    /// # Errors
    /// Fails when the relay has fallen too far behind.
    pub fn play(&mut self, frame: InputFrame) -> Result<(), InputBookError> {
        self.is_ahead = true;
        self.own.push(frame);
        self.own.check_lead(self.given)
    }

    /// Gives newly contiguous inputs by place. Ignore packets from an
    /// earlier game before using their acknowledgements.
    pub fn receive(&mut self, game: GameNumber, update: HostUpdate) -> Vec<(RoomPlace, Vec<InputFrame>)> {
        if update.game != game {
            return Vec::new();
        }
        // What was sent before may come after.
        self.given = self.given.max(update.heard);
        self.own.forget_before(self.given);
        // Who has come since then is told in another way, which may take longer.
        if update.entrances != self.entrances {
            return Vec::new();
        }
        let others = update.others.into_iter();
        let news = others
            .filter_map(|(place, run)| self.hear(place, run.into_ticks()).map(|frames| (place, frames)));
        news.collect()
    }

    /// Adds what somebody has played, and gives what is new.
    fn hear(
        &mut self,
        place: RoomPlace,
        ticks: impl Iterator<Item = (u32, InputFrame)>,
    ) -> Option<Vec<InputFrame>> {
        let book = self.others.entry(place).or_default();
        let frames = book.receive(ticks);
        // The game keeps what it has not played yet.
        book.forget_before(book.count());
        (!frames.is_empty()).then_some(frames)
    }

    /// Goes on from a game that others play already, where somebody has come some times.
    pub fn take_up(&mut self, past: &GamePast, entrances: u32) {
        self.entrances = entrances;
        let places = past.places.iter();
        self.others = places
            .map(|(place, past)| (*place, InputBook::from_tick(past.given)))
            .collect();
    }

    /// Uses a part of what somebody has played since then, and gives what is new.
    ///
    /// # Errors
    /// Fails when the log cannot be unpacked.
    pub fn read_log(
        &mut self,
        place: RoomPlace,
        log: &InputLog,
    ) -> Result<Option<Vec<InputFrame>>, InputLogError> {
        Ok(self.hear(place, log.unpack()?))
    }

    /// Somebody comes into the game, whose place somebody else may have had.
    pub fn enter(&mut self, place: RoomPlace) {
        self.entrances += 1;
        self.others.insert(place, InputBook::default());
    }

    /// What it is to be told at a moment, if anything is.
    pub fn update(&mut self, game: GameNumber, now: Duration) -> Option<GuestUpdate> {
        let own = self.own.run(RunRequest {
            heard: self.given,
            sent: self.given,
            light: PeerUpdate::OWN_ROOM,
            room: PeerUpdate::OWN_ROOM,
        });
        let since = now.saturating_sub(self.told_at);
        let is_due = self.is_ahead || since >= LIVELY_TIME || (!own.is_empty() && since >= REPEAT_TIME);
        if !is_due {
            return None;
        }
        (self.is_ahead, self.told_at) = (false, now);
        let mut heard = [0; RoomPlace::COUNT];
        for (place, book) in &self.others {
            heard[place.index()] = book.count();
        }
        Some(GuestUpdate {
            game,
            entrances: self.entrances,
            own,
            heard,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::InputRun;

    fn frame(value: u8) -> InputFrame {
        InputFrame::try_from(vec![value]).expect("a tick")
    }

    fn game() -> GameNumber {
        GameNumber::default().next()
    }

    fn run(first: u32, values: &[u8]) -> InputRun {
        InputRun::taken(first, values.iter().copied().map(frame), PeerUpdate::OWN_ROOM)
    }

    fn told(heard: u32, first: u32, values: &[u8]) -> HostUpdate {
        HostUpdate {
            game: game(),
            entrances: 0,
            heard,
            others: BTreeMap::from([(RoomPlace::HOST, run(first, values))]),
        }
    }

    #[test]
    fn what_is_played_is_repeated_until_it_has_come() {
        let mut exchange = GameExchange::default();
        let now = Duration::from_secs(1);
        exchange.play(frame(1)).expect("some room");
        let expected = |values: &[u8]| run(0, values);
        assert_eq!(
            exchange.update(game(), now).expect("an update").own,
            expected(&[1])
        );
        assert_eq!(exchange.update(game(), now), None);
        exchange.play(frame(2)).expect("some room");
        assert_eq!(
            exchange.update(game(), now).expect("an update").own,
            expected(&[1, 2])
        );
        let later = now + REPEAT_TIME;
        assert_eq!(
            exchange.update(game(), later).expect("an update").own,
            expected(&[1, 2])
        );
        exchange.receive(game(), told(2, 0, &[]));
        assert_eq!(exchange.update(game(), later + REPEAT_TIME), None);
        assert!(
            exchange
                .update(game(), later + LIVELY_TIME)
                .expect("an update")
                .own
                .is_empty()
        );
    }

    #[test]
    fn the_ticks_of_the_others_come_once() {
        let mut exchange = GameExchange::default();
        let news = exchange.receive(game(), told(0, 0, &[5, 6]));
        assert_eq!(news, [(RoomPlace::HOST, vec![frame(5), frame(6)])]);
        assert!(exchange.receive(game(), told(0, 0, &[5, 6])).is_empty());
        let update = exchange.update(game(), LIVELY_TIME).expect("an update");
        assert_eq!(update.heard[..3], [2, 0, 0]);
    }

    #[test]
    fn what_was_said_before_somebody_came_is_left() {
        let mut exchange = GameExchange::default();
        exchange.receive(game(), told(0, 0, &[5]));
        exchange.enter(RoomPlace::HOST);
        assert!(exchange.receive(game(), told(0, 0, &[5, 6])).is_empty());
        let update = HostUpdate {
            entrances: 1,
            ..told(0, 0, &[7])
        };
        assert_eq!(exchange.receive(game(), update).len(), 1);
        let update = exchange.update(game(), LIVELY_TIME).expect("an update");
        assert_eq!((update.entrances, update.heard[0]), (1, 1));
    }

    #[test]
    fn stale_game_does_not_acknowledge_new_inputs() {
        let mut exchange = GameExchange::default();
        exchange.play(frame(9)).expect("some room");
        let current = game().next();
        assert!(exchange.receive(current, told(1, 0, &[7])).is_empty());
        let update = exchange.update(current, Duration::ZERO).expect("still unsent");
        assert_eq!(update.own, run(0, &[9]));
        assert_eq!(update.heard[0], 0);
    }

    #[test]
    fn late_join_log_and_live_inputs_overlap_once() {
        let mut exchange = GameExchange::default();
        let host = RoomPlace::HOST;
        let past = GamePast {
            data: Default::default(),
            tick: 20,
            seats: 2,
            places: [(host, crate::room::PlacePast { given: 18, quiet: 0 })].into(),
        };
        exchange.take_up(&past, 0);
        let log = InputLog::pack(17, &[frame(1), frame(2), frame(3)]).expect("short log");
        assert_eq!(
            exchange.read_log(host, &log).expect("read log"),
            Some(vec![frame(2), frame(3)])
        );
        assert_eq!(
            exchange.receive(game(), told(0, 19, &[3, 4])),
            [(host, vec![frame(4)])]
        );
        assert_eq!(exchange.read_log(host, &log).expect("repeat log"), None);
        assert_eq!(exchange.update(game(), LIVELY_TIME).expect("heard").heard[0], 21);
    }
}
