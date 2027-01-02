//! A two-seat diagnostic on a pinned Capsule server. Only the local
//! controller is sampled. The other controller must arrive from the relay.
use super::*;
use crate::{
    game::Game,
    room::{self, SEED, TICKS},
};
use capsule_content::library::VoiceLengths;
use capsule_network::{
    exchange::{GameExchange, InputFrame},
    lockstep::{DigestWatch, InputDelay, Lockstep, PlacePlay},
    message::{FriendMessage, Knock, PeerUpdate, StateDigest},
    party::{MemberState, PartyState},
    room::{GameNumber, RoomOffer, RoomPlace},
};
use capsule_simulation::input::{UnitCommand, WrittenTick};
use std::{collections::BTreeMap, time::Duration};

type Offer = RoomOffer<VoiceLengths, BTreeMap<String, ()>>;
const INTERVAL: u32 = 120;

#[derive(PartialEq, Eq)]
enum Stage {
    Connect,
    Advertise,
    Search,
    Knock,
    Ready,
    Start,
    Bring,
    Play,
    Leaving,
    Done,
}

pub struct Client {
    connection: Check,
    stage: Stage,
    own: RoomPlace,
    other: RoomPlace,
    partner: Option<PlayerName>,
    offers: BTreeMap<RoomPlace, Offer>,
    number: GameNumber,
    search_at: Instant,
    progress: Instant,
    play: Option<Play>,
}

struct Play {
    clock: Lockstep,
    exchange: GameExchange,
    watch: DigestWatch,
    sampled: u32,
    compared: u32,
}

impl Client {
    pub fn new(game: &Game, server: Server, guest: bool) -> Result<Self> {
        let own = RoomPlace::try_from(u8::from(guest))?;
        let other = RoomPlace::try_from(u8::from(!guest))?;
        let lib = &game.library;
        // Take measurements before starting the network deadlines. The
        // offer has no access to Story or any other local save fields.
        let voices = VoiceLengths::measure(lib, |name| {
            capsule_audio::stream::recording_length(lib.assets.open(name).ok()?)
                .ok()
                .flatten()
        });
        let offer = Offer {
            seed: SEED + own.index() as u64,
            edition: lib.assets.disc().image.game_id().to_owned(),
            voices,
            saved: Default::default(),
            gifts: vec![],
            prizes: vec![],
            note: Default::default(),
        };
        let connection = Check::connect(
            server,
            Fingerprint {
                // Keep this fixed scenario isolated from ordinary parties.
                version: "vita-duel-1".parse()?,
                disc: "GG4".parse()?,
                sources: 0,
                content: 0,
            },
        )?;
        Ok(Self {
            connection,
            stage: Stage::Connect,
            own,
            other,
            partner: None,
            offers: BTreeMap::from([(own, offer)]),
            number: GameNumber::default(),
            search_at: Instant::now(),
            progress: Instant::now(),
            play: None,
        })
    }

    pub fn status(&self) -> &'static str {
        match self.stage {
            Stage::Connect => self.connection.status(),
            Stage::Advertise => "Waiting for a second player...",
            Stage::Search => "Looking for a test party...",
            Stage::Knock => "Joining the test party...",
            Stage::Ready | Stage::Start => "Waiting for both players to be ready...",
            Stage::Bring => "Agreeing on the battle and voice timing...",
            Stage::Play => "Waiting for the other player...",
            Stage::Leaving => "Closing the test battle...",
            Stage::Done => "Both players verified all five checkpoints.",
        }
    }

    fn send(&mut self, message: GuestMessage) -> Result<()> {
        self.connection.party()?.tell(PeerMessage::Guest(message))
    }

    pub fn gather(&mut self) -> Result<Option<VoiceLengths>> {
        ensure!(
            self.progress.elapsed() < Duration::from_secs(60),
            "Party timed out"
        );
        if self.stage == Stage::Connect {
            if self.connection.step()? {
                if self.own == RoomPlace::HOST {
                    self.send(GuestMessage::Show(true))?;
                    self.stage = Stage::Advertise;
                } else {
                    self.stage = Stage::Search;
                }
            }
            return Ok(None);
        }
        if self.stage == Stage::Search && Instant::now() >= self.search_at {
            self.send(GuestMessage::AskParties(Box::new(
                self.connection.fingerprint.clone(),
            )))?;
            self.search_at = Instant::now() + Duration::from_secs(1);
        }
        self.pump()?;
        if self.stage != Stage::Play {
            return Ok(None);
        }
        let agreed = Offer::agree(self.offers.iter().map(|(&p, o)| (p, o)), VoiceLengths::longest)?;
        ensure!(agreed.seed == SEED, "Unexpected battle seed");
        let clock = &self.play.as_ref().context("No battle clock")?.clock;
        checkpoint!(
            "Server room: player={} host edition={} delay={}",
            self.own.index() + 1,
            agreed.edition,
            clock.delay()
        );
        self.offers.clear();
        Ok(Some(agreed.voices))
    }

    fn party(&mut self, state: PartyState) -> Result<()> {
        let me = state
            .members
            .get(state.own)
            .context("Missing local party member")?;
        ensure!(
            me.key == self.connection.key.public() && me.name == self.connection.name,
            "Wrong account"
        );
        if self.stage == Stage::Leaving {
            if me.state != MemberState::Playing {
                self.stage = Stage::Done;
            }
            return Ok(());
        }
        // A faster partner can receive our last digest and sign out
        // before we read their digest and the following party change.
        if self.play.as_ref().is_some_and(|p| p.compared == TICKS)
            || self.stage == Stage::Search
            || matches!(self.stage, Stage::Advertise | Stage::Knock) && state.members.len() == 1
        {
            return Ok(());
        }
        ensure!(
            state.own == self.own.index() && state.members.len() == 2,
            "Test needs two players"
        );
        let name = &state.members[self.other.index()].name;
        ensure!(self.partner.as_ref().is_none_or(|n| n == name), "Party changed");
        if matches!(self.stage, Stage::Knock | Stage::Advertise) {
            self.partner = Some(name.clone());
            if self.own == RoomPlace::HOST {
                self.send(GuestMessage::Show(false))?;
            }
            self.send(GuestMessage::Ready(true))?;
            self.stage = Stage::Ready;
        }
        if self.stage == Stage::Ready && self.own == RoomPlace::HOST && state.is_ready() {
            self.send(GuestMessage::Start)?;
            self.stage = Stage::Start;
        }
        Ok(())
    }

    fn hear(&mut self, message: HostMessage) -> Result<()> {
        match message {
            HostMessage::Parties(parties) if self.stage == Stage::Search => {
                let mut matching = parties.into_iter().filter(|p| {
                    p.players == 1 && p.difference.is_none() && p.pass.host == self.connection.server.key
                });
                let Some(party) = matching.next() else {
                    return Ok(());
                };
                ensure!(matching.next().is_none(), "More than one test party");
                self.partner = Some(party.first);
                let knock = Knock {
                    fingerprint: self.connection.fingerprint.clone(),
                    is_ready: false,
                    note: Default::default(),
                    word: Some(party.pass.word),
                };
                self.connection
                    .party()?
                    .tell(PeerMessage::Friend(FriendMessage::Knock(Box::new(knock))))?;
                self.stage = Stage::Knock;
            }
            HostMessage::Party(state) => self.party(state)?,
            HostMessage::Gathering { game, place, players }
                if matches!(self.stage, Stage::Ready | Stage::Start) =>
            {
                ensure!(
                    place == self.own
                        && players.len() == 2
                        && players
                            .iter()
                            .any(|p| p.place == place && p.name == self.connection.name)
                        && players
                            .iter()
                            .any(|p| p.place == self.other && Some(&p.name) == self.partner.as_ref()),
                    "Unexpected room assignment"
                );
                self.number = game;
                self.send(GuestMessage::Bring {
                    game,
                    data: self.offers[&place].pack()?,
                })?;
                self.stage = Stage::Bring;
            }
            HostMessage::Brought { place, data } if self.stage == Stage::Bring => {
                ensure!(
                    place == self.other && !self.offers.contains_key(&place),
                    "Unexpected player offer"
                );
                let offer = Offer::unpack(&data)?;
                ensure!(
                    offer.seed == SEED + place.index() as u64
                        && matches!(offer.edition.as_str(), "GG4E08" | "GG4P08" | "GG4J08")
                        && offer.saved.is_empty()
                        && offer.gifts.is_empty()
                        && offer.prizes.is_empty(),
                    "Invalid test offer"
                );
                self.offers.insert(place, offer);
            }
            HostMessage::Starting { trip } if self.stage == Stage::Bring => {
                ensure!(self.offers.len() == 2, "Missing second offer");
                self.play = Some(Play {
                    clock: Lockstep::new(self.own, [self.other], InputDelay::new(trip, 60)),
                    exchange: Default::default(),
                    watch: Default::default(),
                    sampled: 0,
                    compared: 0,
                });
                self.progress = Instant::now();
                self.stage = Stage::Play;
            }
            HostMessage::Compared { place, state } if self.stage == Stage::Play => {
                let play = self.play.as_mut().context("No battle clock")?;
                ensure!(
                    place == self.other && state.tick == play.compared + INTERVAL && state.tick <= TICKS,
                    "Unexpected checkpoint"
                );
                play.watch.hear(place, state)?;
                play.compared = state.tick;
            }
            HostMessage::Left { .. } if self.play.as_ref().is_some_and(|p| p.compared == TICKS) => (),
            HostMessage::Cancelled | HostMessage::Left { .. } | HostMessage::Over | HostMessage::Expelled => {
                anyhow::bail!("The other player left the test")
            }
            _ => anyhow::bail!("Unexpected server message during {}", self.status()),
        }
        Ok(())
    }

    fn pump(&mut self) -> Result<()> {
        self.connection.pump()?;
        for _ in 0..16 {
            let Some(message) = self.connection.party()?.direct.hear()? else {
                break;
            };
            match message {
                PeerMessage::Host(message) => self.hear(message)?,
                PeerMessage::Friend(FriendMessage::Shut(reason)) => {
                    anyhow::bail!("Party refused: {reason:?}")
                }
                _ => anyhow::bail!("Unexpected party reply"),
            }
            if self.stage == Stage::Done {
                break;
            }
        }
        Ok(())
    }

    /// Keep acknowledgements and resends flowing even when a tick stalls.
    /// Sampling follows the local input stream, independent of retries.
    fn exchange(&mut self, controller: Option<&WrittenTick>) -> Result<()> {
        let tick = self.play.as_ref().context("No battle clock")?.clock.tick();
        ensure!(
            self.progress.elapsed() < SERVER_CALL_TIME,
            "No progress from the other player after tick {tick}"
        );
        self.pump()?;
        if self.stage != Stage::Play {
            return Ok(());
        }
        let elapsed = self.connection.since.elapsed();
        let line = self.connection.party()?;
        let play = self.play.as_mut().context("No battle clock")?;
        for _ in 0..32 {
            let Some(update) = line.direct.update()? else {
                break;
            };
            let PeerUpdate::Host(update) = update else {
                anyhow::bail!("Expected a host update")
            };
            for (place, frames) in play.exchange.receive(self.number, update) {
                ensure!(place == self.other, "Unknown controller");
                play.clock.receive(place, frames);
            }
        }
        while play.clock.tick() < TICKS && play.clock.wants_own() {
            play.sampled += 1;
            let bytes = match controller {
                Some(sample) => postcard::to_allocvec(sample)?,
                None => postcard::to_allocvec(&room::input(self.own.index(), play.sampled))?,
            };
            let frame: InputFrame = bytes.try_into()?;
            play.clock.give_own(frame.clone());
            play.exchange.play(frame)?;
        }
        if let Some(update) = play.exchange.update(self.number, elapsed) {
            line.direct.play(&PeerUpdate::Guest(update))?;
            line.flush()?;
        }
        Ok(())
    }

    /// Exchange the first real samples while the loading screen is still
    /// visible. The initial quiet ticks alone do not imply a ready peer.
    pub fn primed(&mut self, controller: Option<&WrittenTick>) -> Result<bool> {
        self.exchange(controller)?;
        let clock = &self.play.as_ref().context("No battle clock")?.clock;
        ensure!(clock.tick() == 0, "Already playing");
        Ok(clock.known() > clock.delay())
    }

    pub fn next(&mut self, controller: Option<&WrittenTick>) -> Result<Option<[WrittenTick; 2]>> {
        self.exchange(controller)?;
        let play = self.play.as_mut().context("No battle clock")?;
        let Some(inputs) = play.clock.advance(Instant::now()) else {
            return Ok(None);
        };
        let mut commands = std::array::from_fn(|_| WrittenTick::new(UnitCommand::default(), 0));
        for place in [self.own, self.other] {
            match &inputs[&place] {
                PlacePlay::Quiet => (),
                PlacePlay::Gone => anyhow::bail!("Lost controller"),
                PlacePlay::Frame(frame) => commands[place.index()] = postcard::from_bytes(frame.as_bytes())?,
            }
        }
        self.progress = Instant::now();
        Ok(Some(commands))
    }

    pub fn compare(&mut self, duel: &room::Duel) -> Result<()> {
        let play = self.play.as_mut().context("No battle clock")?;
        let tick = duel.ticks();
        ensure!(tick == play.clock.tick(), "Battle clock drift");
        if tick % INTERVAL == 0 {
            let state = StateDigest {
                tick,
                digest: duel.digest(),
            };
            play.watch.tell(state)?;
            self.send(GuestMessage::Compare {
                game: self.number,
                state,
            })?;
        }
        Ok(())
    }

    /// Wait for the server to acknowledge leaving, so the final reliable
    /// comparison cannot be discarded by closing the socket too soon.
    pub fn finish(&mut self) -> Result<bool> {
        self.exchange(None)?;
        if self.stage == Stage::Play
            && self
                .play
                .as_ref()
                .is_some_and(|p| p.compared == TICKS && p.clock.tick() == TICKS)
        {
            self.send(GuestMessage::LeaveGame(self.number))?;
            self.stage = Stage::Leaving;
        }
        Ok(self.stage == Stage::Done)
    }
}

#[cfg(not(target_os = "vita"))]
pub fn run(mut game: Game, server: Server, guest: bool) -> Result<()> {
    let shelf = room::shelf(&mut game, |_| Ok(()))?;
    let (plan, deployment) = room::plan(&game)?;
    let scene = game.deploy(plan, deployment, true)?;
    let mut duel = room::Duel::open(&shelf, scene, usize::from(guest), SEED, room::arguments()?)?;
    let mut client = Client::new(&game, server, guest)?;
    let mut status = "";
    let wait = || std::thread::sleep(Duration::from_millis(2));
    let voices = loop {
        if client.status() != status {
            status = client.status();
            println!("{status}");
        }
        if let Some(voices) = client.gather()? {
            break voices;
        }
        wait();
    };
    duel.agree_voices(voices)?;
    while !client.primed(None)? {
        wait();
    }
    let mut due = Instant::now();
    for tick in 1..=TICKS {
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        let inputs = loop {
            if let Some(inputs) = client.next(None)? {
                break inputs;
            }
            wait();
        };
        due = (due + Duration::from_secs(1) / 60).max(Instant::now());
        ensure!(duel.advance(inputs)?.is_none(), "Unexpected screen transition");
        client.compare(&duel)?;
        if tick % INTERVAL == 0 {
            println!(
                "tick={tick} session={:016x} battle={:016x}",
                duel.digest(),
                duel.scene.battle.digest()
            );
        }
    }
    while !client.finish()? {
        wait()
    }
    println!(
        "{} {} advances, {} paused",
        client.status(),
        duel.advances,
        duel.pauses
    );
    Ok(())
}
