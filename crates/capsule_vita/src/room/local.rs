//! Two local clients of the regular Capsule input protocol. The relay
//! deliberately loses and reorders packets, without opening any sockets.
use super::*;
use capsule_network::{
    account::PublicKey,
    exchange::{GameExchange, InputFrame},
    hub::HostRoom,
    lockstep::{InputDelay, Lockstep, PlacePlay},
    message::{self, GuestMessage, HostMessage, PeerMessage, PeerUpdate},
    room::{GameNumber, RoomPlace},
};
use std::time::{Duration, Instant};
mod relay;

/// The second player has paused and moved the cursor to Quit. Catch up
/// here so the first new inputs must resume an existing pause.
pub const JOIN_TICK: u32 = 280;

pub struct Pair {
    places: [RoomPlace; 2],
    clocks: [Lockstep; 2],
    peers: [GameExchange; 2],
    host: HostRoom,
    keys: [PublicKey; 2],
    edition: String,
    late: Vec<u8>,
    start: Instant,
    viewer: Option<Box<Viewer>>,
}

struct Viewer {
    history: resume::History,
    key: PublicKey,
    place: RoomPlace,
}

impl Pair {
    pub fn new(game: &Game) -> Result<Self> {
        let places = [RoomPlace::HOST, RoomPlace::try_from(1)?];
        let edition = game.library.assets.disc().image.game_id().to_owned();
        let keys = [relay::key(0), relay::key(1)];
        let (host, delay) = relay::gather(keys, places, &edition)?;
        Ok(Self {
            places,
            clocks: [0, 1].map(|i| Lockstep::new(places[i], [places[1 - i]], delay)),
            peers: Default::default(),
            host,
            keys,
            edition,
            late: Vec::new(),
            start: Instant::now(),
            viewer: None,
        })
    }

    /// In the offline diagnostic, act as the desktop host until a late
    /// viewer has the opening and both input histories. No second battle
    /// or copy of the content library is needed on the handheld.
    pub fn join(
        &mut self,
        shelf: &SceneShelf,
        scene: Match,
        plan: &capsule_content::definition::battle::BattlePlan,
    ) -> Result<Duel> {
        use capsule_network::message::GamePast;
        use capsule_session::{RoomContent, RoomPast, SessionPast, SoundsPast};
        let mut opening = ScreenOpening::new(SCREEN.parse()?, SEED);
        opening.arguments = arguments()?;
        let snapshot = RoomPast::<String> {
            session: SessionPast::before(&opening, Some(plan), None),
            sounds: SoundsPast {
                chance: SEED,
                ..Default::default()
            },
            content: RoomContent {
                edition: shelf.library().assets.disc().image.game_id().to_owned(),
                voices: Default::default(),
                gifts: vec![],
                prizes: vec![],
            },
        };
        let past = GamePast {
            tick: self.clocks[0].tick(),
            places: self.clocks[0].past(),
            seats: 4,
            data: snapshot.pack()?,
        };
        relay::keep(&mut self.host, past)?;
        for tick in 1..=JOIN_TICK {
            self.next(tick)?;
        }
        let (key, place, frames) = relay::join(&mut self.host, &self.edition)?;
        let mut frames = frames.into_iter();
        let opening = frames.next().context("No checkpoint")?;
        let (duel, mut history) = resume::History::take_up(shelf, scene, 1, plan, &opening)?;
        for frame in frames {
            history.receive(&frame)?;
        }
        self.viewer = Some(Box::new(Viewer { history, key, place }));
        Ok(duel)
    }

    pub fn catch_up(&mut self, duel: &mut Duel) -> Result<bool> {
        let viewer = self.viewer.as_mut().context("Missing viewer")?;
        // The host's log also contains inputs queued ahead of the
        // displayed tick. Leave those on the clock for the live handoff.
        if duel.ticks() >= JOIN_TICK {
            return Ok(false);
        }
        let advanced = viewer.history.advance(duel)?;
        if advanced && duel.ticks() == JOIN_TICK {
            let tick = relay::arrive(&mut self.host, self.keys, viewer)?;
            for (peer, clock) in self.peers.iter_mut().zip(&mut self.clocks) {
                peer.enter(viewer.place);
                clock.enter(viewer.place, tick);
            }
            viewer.history.enter(viewer.place, tick);
        }
        Ok(advanced)
    }

    fn relay(&mut self, from: RoomPlace, bytes: &[u8]) -> Result<()> {
        let PeerUpdate::Guest(update) = message::read(bytes)? else {
            anyhow::bail!("Expected guest packet")
        };
        ensure!(update.game == self.host.number(), "Unexpected game");
        self.host.receive(from, update)?;
        Ok(())
    }

    pub fn next(&mut self, tick: u32) -> Result<[[WrittenTick; 2]; 2]> {
        self.next_with(tick, [input(0, tick), input(1, tick)])
    }

    /// Give each peer its own controller sample. The local seat must play
    /// the decoded, delayed input just like its partner.
    pub fn next_with(&mut self, tick: u32, samples: [WrittenTick; 2]) -> Result<[[WrittenTick; 2]; 2]> {
        let elapsed = Duration::from_secs_f64(f64::from(tick) / 60.);
        let time = self.start + elapsed;
        let game = self.host.number();
        for (i, sample) in samples.iter().enumerate() {
            while self.clocks[i].wants_own() {
                let frame: InputFrame = postcard::to_allocvec(sample)?.try_into()?;
                self.clocks[i].give_own(frame.clone());
                self.peers[i].play(frame)?;
            }
        }
        let packet = |peer: &mut GameExchange| -> Result<_> {
            let update = peer.update(game, elapsed).context("Missing client update")?;
            Ok(message::written(&PeerUpdate::Guest(update))?)
        };
        let host = packet(&mut self.peers[0])?;
        let guest = packet(&mut self.peers[1])?;
        self.relay(self.places[0], &host)?;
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
                self.relay(self.places[1], &guest)?;
                let late = std::mem::take(&mut self.late);
                self.relay(self.places[1], &late)?;
            }
            _ => {
                self.relay(self.places[1], &guest)?;
            }
        }
        if let Some(viewer) = &mut self.viewer
            && let Some(packet) = viewer.history.packet(game, elapsed)?
        {
            let place = viewer.place;
            self.relay(place, &packet)?;
        }
        for (key, update) in self.host.updates(elapsed) {
            let bytes = message::written(&PeerUpdate::Host(update))?;
            let PeerUpdate::Host(update) = message::read(&bytes)? else {
                anyhow::bail!("Expected host packet")
            };
            if let Some(viewer) = self.viewer.as_mut().filter(|v| v.key == key) {
                viewer.history.update(game, update);
                continue;
            }
            let i = self
                .keys
                .iter()
                .position(|&k| k == key)
                .context("Unknown recipient")?;
            if i == 1 && tick == 239 {
                continue;
            }
            let received = self.peers[i].receive(game, update.clone());
            ensure!(self.peers[i].receive(game, update).is_empty(), "Duplicate input");
            if i == 0 && tick == 120 {
                ensure!(
                    received.first().is_some_and(|(_, frames)| frames.len() == 3),
                    "Lost inputs not recovered"
                );
            }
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
        if let Some(viewer) = &mut self.viewer {
            let seen = viewer.history.next()?.context("Viewer fell behind")?;
            ensure!(seen == commands[0], "Viewer input mismatch at tick {tick}");
            commands[0] = seen;
        }
        ensure!(commands[0] == commands[1], "Peers disagree at tick {tick}");
        Ok(commands)
    }
}
