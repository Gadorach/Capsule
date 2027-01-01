//! Two local clients of the regular Capsule input protocol. The relay
//! deliberately loses and reorders packets, without opening any sockets.
use super::*;
use capsule_network::{
    exchange::{GameExchange, InputBook, InputFrame, RunRequest},
    lockstep::{InputDelay, Lockstep, PlacePlay},
    message::{self, HostUpdate, PeerUpdate},
    room::{GameNumber, RoomPlace},
};
use std::time::{Duration, Instant};

#[derive(Default)]
struct RelayBook {
    inputs: InputBook,
    acknowledged: u32,
    sent: u32,
}

impl RelayBook {
    fn packet(&mut self, game: GameNumber, from: RoomPlace, heard: u32) -> Result<Vec<u8>> {
        let run = self.inputs.run(RunRequest {
            heard: self.acknowledged,
            sent: self.sent,
            light: PeerUpdate::share(PeerUpdate::LIGHT, 1),
            room: PeerUpdate::share(PeerUpdate::ROOM, 1),
        });
        self.sent = run.end();
        let update = HostUpdate {
            game,
            heard,
            others: [(from, run)].into(),
            ..Default::default()
        };
        Ok(message::written(&PeerUpdate::Host(update))?)
    }
}

pub struct Pair {
    places: [RoomPlace; 2],
    clocks: [Lockstep; 2],
    peers: [GameExchange; 2],
    books: [RelayBook; 2],
    number: GameNumber,
    late: Vec<u8>,
    start: Instant,
}

impl Pair {
    pub fn new() -> Result<Self> {
        let places = [RoomPlace::HOST, RoomPlace::try_from(1)?];
        let delay = InputDelay::new(Duration::ZERO, 60);
        Ok(Self {
            places,
            clocks: [0, 1].map(|i| Lockstep::new(places[i], [places[1 - i]], delay)),
            peers: Default::default(),
            books: Default::default(),
            number: GameNumber::default().next(),
            late: Vec::new(),
            start: Instant::now(),
        })
    }

    fn relay(&mut self, from: usize, bytes: &[u8]) -> Result<usize> {
        let PeerUpdate::Guest(update) = message::read(bytes)? else {
            anyhow::bail!("Expected guest packet")
        };
        ensure!(update.game == self.number, "Unexpected game");
        let other = &mut self.books[1 - from];
        other.acknowledged = other.acknowledged.max(update.heard[1 - from]);
        other.inputs.forget_before(other.acknowledged);
        let own = &mut self.books[from];
        let frames = own.inputs.receive(update.own.into_ticks());
        own.inputs.check_lead(own.acknowledged)?;
        Ok(frames.len())
    }

    pub fn next(&mut self, tick: u32) -> Result<[[WrittenTick; 2]; 2]> {
        let elapsed = Duration::from_secs_f64(f64::from(tick) / 60.);
        let time = self.start + elapsed;
        for i in 0..2 {
            while self.clocks[i].wants_own() {
                let frame: InputFrame = postcard::to_allocvec(&input(i, tick))?.try_into()?;
                self.clocks[i].give_own(frame.clone());
                self.peers[i].play(frame)?;
            }
        }
        let packet = |peer: &mut GameExchange| -> Result<_> {
            let update = peer
                .update(self.number, elapsed)
                .context("Missing client update")?;
            Ok(message::written(&PeerUpdate::Guest(update))?)
        };
        let host = packet(&mut self.peers[0])?;
        let guest = packet(&mut self.peers[1])?;
        self.relay(0, &host)?;
        match tick {
            118 => (),
            119 => self.late = guest,
            120 => {
                let clock = &mut self.clocks[0];
                let before = clock.tick();
                ensure!(
                    clock.advance(time).is_none() && before == clock.tick(),
                    "Advanced without input"
                );
                ensure!(clock.awaited().eq([self.places[1]]), "Wrong player awaited");
                ensure!(self.relay(1, &guest)? == 3, "Lost inputs not recovered");
                let late = std::mem::take(&mut self.late);
                ensure!(self.relay(1, &late)? == 0, "Replayed late input");
            }
            _ => {
                self.relay(1, &guest)?;
            }
        }
        for i in [1, 0] {
            let heard = self.books[i].inputs.count();
            let bytes = self.books[1 - i].packet(self.number, self.places[1 - i], heard)?;
            let PeerUpdate::Host(update) = message::read(&bytes)? else {
                anyhow::bail!("Expected host packet")
            };
            if i == 1 && tick == 239 {
                continue;
            }
            let received = self.peers[i].receive(self.number, update.clone());
            ensure!(
                self.peers[i].receive(self.number, update).is_empty(),
                "Duplicate input"
            );
            if i == 1 && tick == 240 {
                ensure!(
                    received.first().is_some_and(|(_, frames)| frames.len() == 2),
                    "Relay resend missing"
                );
            }
            for (place, frames) in received {
                self.clocks[i].receive(place, frames);
            }
        }
        let mut commands =
            std::array::from_fn(|_| std::array::from_fn(|_| WrittenTick::new(UnitCommand::default(), 0)));
        for (clock, pair) in self.clocks.iter_mut().zip(&mut commands) {
            let played = clock
                .advance(time + Duration::from_millis(1))
                .context("Inputs missing")?;
            ensure!(clock.tick() == tick, "Unexpected lockstep tick");
            for (place, output) in self.places.into_iter().zip(pair) {
                match &played[&place] {
                    PlacePlay::Quiet => (),
                    PlacePlay::Gone => anyhow::bail!("Lost a player"),
                    PlacePlay::Frame(frame) => *output = postcard::from_bytes(frame.as_bytes())?,
                }
            }
        }
        if tick == TICKS {
            ensure!(
                self.books
                    .iter()
                    .all(|book| book.inputs.count() == TICKS && book.inputs.kept() == 1),
                "Unexpected input history"
            );
        }
        Ok(commands)
    }
}
