//! Local interoperability checks. Nothing here opens a socket or a room.
use crate::game::Game;
use anyhow::{Context, Result};
use capsule_network::{
    exchange::{InputBook, InputFrame, RunRequest},
    lockstep::{DigestWatch, InputDelay, Lockstep, PlacePlay},
    message::{self, GuestUpdate, HostUpdate, PeerUpdate, StateDigest},
    room::RoomPlace,
};
use capsule_simulation::{
    angle::Heading,
    input::{UnitCommand, WrittenTick},
};
use glam::Vec2;
use std::time::{Duration, Instant};

// RoomOffer serializes the voices field as JSON inside SharedData. Measure
// the Vita import separately from the full desktop library, then negotiate
// the same per-clip maximum that both sides use to time dialogue.
#[test]
#[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
fn voice_timings_match_desktop_and_round_trip_between_editions() -> Result<()> {
    use capsule_audio::stream::recording_length;
    use capsule_content::library::{ContentLibrary, VoiceLengths};
    use capsule_network::message::SharedData;
    let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
    let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
    let paths = crate::paths(disc.into(), "../../content");
    let (mut vita, _) = crate::cache::load(paths.clone(), std::path::Path::new(&cache))?;
    let measure = |lib: &ContentLibrary| {
        VoiceLengths::measure(lib, |name| {
            recording_length(lib.assets.open(name).ok()?).ok().flatten()
        })
    };
    let own = measure(&vita);
    let desktop = measure(&ContentLibrary::load(&paths)?);
    let encode = |times: &VoiceLengths| -> Result<VoiceLengths> {
        let data = SharedData::pack(&serde_json::to_vec(times)?)?;
        Ok(serde_json::from_slice(&data.unpack()?)?)
    };
    assert!(
        encode(&own)? == desktop,
        "Vita and desktop disagree on clip durations"
    );
    let peer = std::env::var_os("CAPSULE_PEER_DISC").map_or_else(
        || Ok(desktop),
        |disc| -> Result<_> {
            let other = ContentLibrary::load(&crate::paths(disc.into(), "../../content"))?;
            Ok(measure(&other))
        },
    )?;
    let agreed = own.clone().longest(&encode(&peer)?)?;
    assert!(
        agreed == peer.longest(&encode(&own)?)?,
        "Voice timing depends on host"
    );
    own.give(&mut vita);
    let clips = |lib: &ContentLibrary| {
        lib.voices
            .values()
            .flat_map(|v| v.clips.values().map(|c| c.length.unwrap_or(0)))
            .collect::<Vec<_>>()
    };
    let local = clips(&vita);
    agreed.give(&mut vita);
    let merged = clips(&vita);
    assert!(local.iter().any(|&length| length > 0));
    assert!(local.iter().zip(&merged).all(|(a, b)| b >= a));
    let longer = local.iter().zip(&merged).filter(|(a, b)| b > a).count();
    eprintln!(
        "Voice agreement: {} speakers, {} clips, {longer} extended",
        vita.voices.len(),
        local.len()
    );
    Ok(())
}

fn write(command: UnitCommand) -> Result<InputFrame> {
    Ok(postcard::to_allocvec(&WrittenTick::new(command, 0))?.try_into()?)
}
fn read(input: &PlacePlay) -> UnitCommand {
    let PlacePlay::Frame(frame) = input else {
        return UnitCommand::default();
    };
    postcard::from_bytes::<WrittenTick>(frame.as_bytes())
        .map(|t| t.command())
        .unwrap_or_default()
}

// Exercise the desktop datagrams locally. The host and guest each keep
// unacknowledged inputs and accept only contiguous, previously unseen ticks.
#[derive(Default)]
struct Endpoint {
    outgoing: InputBook,
    incoming: InputBook,
    acknowledged: u32,
    sent: u32,
}
impl Endpoint {
    fn packet(&mut self, host: bool) -> Result<Vec<u8>> {
        let mut request = RunRequest {
            heard: self.acknowledged,
            sent: self.acknowledged,
            light: PeerUpdate::OWN_ROOM,
            room: PeerUpdate::OWN_ROOM,
        };
        if host {
            request.sent = self.sent;
            request.light = PeerUpdate::share(PeerUpdate::LIGHT, 1);
            request.room = PeerUpdate::share(PeerUpdate::ROOM, 1);
        }
        let run = self.outgoing.run(request);
        self.sent = run.end();
        let update = if host {
            PeerUpdate::Host(HostUpdate {
                heard: self.incoming.count(),
                others: [(RoomPlace::HOST, run)].into(),
                ..Default::default()
            })
        } else {
            let mut update = GuestUpdate {
                own: run,
                ..Default::default()
            };
            update.heard[RoomPlace::HOST.index()] = self.incoming.count();
            PeerUpdate::Guest(update)
        };
        Ok(message::written(&update)?)
    }
    fn receive(&mut self, bytes: &[u8], from: RoomPlace, clock: &mut Lockstep) -> Result<usize> {
        let (ack, run) = match message::read(bytes)? {
            PeerUpdate::Guest(update) => (update.heard[RoomPlace::HOST.index()], update.own),
            PeerUpdate::Host(mut update) => {
                (update.heard, update.others.remove(&from).context("Missing host")?)
            }
        };
        self.acknowledged = self.acknowledged.max(ack);
        self.outgoing.forget_before(self.acknowledged);
        let frames = self.incoming.receive(run.into_ticks());
        self.incoming.forget_before(self.incoming.count());
        let count = frames.len();
        clock.receive(from, frames);
        Ok(count)
    }
}

#[test]
fn desktop_input_bytes() -> Result<()> {
    let command = UnitCommand {
        stick: Vec2::new(-0.5, 0.25),
        view: Heading::from_degrees(-90.),
        attack: true,
        previous_reserve: true,
        keeps_target: true,
        ..Default::default()
    };
    let frame = write(command)?;
    assert_eq!(frame.as_bytes(), &[0xc0, 0x20, 0x82, 0x0c, 0, 0, 0xc0]);
    let decoded = read(&PlacePlay::Frame(frame));
    assert!(decoded.stick.abs_diff_eq(command.stick, 0.005));
    assert_eq!(
        decoded,
        UnitCommand {
            stick: decoded.stick,
            ..command
        }
    );
    for n in 0..7 {
        assert_eq!(
            read(&PlacePlay::Frame(vec![0xff; n].try_into()?)),
            UnitCommand::default()
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
fn two_players_wait_and_compare_scripted_and_native_battles() -> Result<()> {
    let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
    let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
    let game = Game::load(
        crate::paths(disc.into(), "../../content"),
        std::path::Path::new(&cache),
    )?;
    let seed = 284857219;
    let mut plan = game.setup(game.defaults(), seed)?;
    plan.teams[1].commanders[0].is_player = true;
    let mut battles = [
        game.deploy(plan.clone(), seed, false)?.battle,
        game.deploy(plan, seed, true)?.battle,
    ];
    let places = [RoomPlace::HOST, RoomPlace::try_from(1)?];
    let delay = InputDelay::new(Duration::ZERO, 60);
    let mut clocks = [0, 1].map(|i| Lockstep::new(places[i], [places[1 - i]], delay));
    let mut watches = [DigestWatch::default(), DigestWatch::default()];
    let now = Instant::now();
    let mut peers = [Endpoint::default(), Endpoint::default()];
    let mut late = Vec::new();
    for tick in 1..=600 {
        let time = now + Duration::from_secs_f64(f64::from(tick) / 60.);
        for i in 0..2 {
            while clocks[i].wants_own() {
                let input = UnitCommand {
                    stick: Vec2::new(if i == 0 { 0.25 } else { -0.25 }, 0.45),
                    view: Heading::from_degrees(if i == 0 { 15. } else { -155. }),
                    attack: tick % 37 < 6,
                    jump: tick % 95 < 12,
                    special: i == 1 && tick % 113 < 7,
                    ..Default::default()
                };
                let frame = write(input)?;
                clocks[i].give_own(frame.clone());
                peers[i].outgoing.push(frame);
                peers[i].outgoing.check_lead(peers[i].acknowledged)?;
            }
        }
        let host = peers[0].packet(true)?;
        let guest = peers[1].packet(false)?;
        peers[1].receive(&host, places[0], &mut clocks[1])?;
        // Lose one datagram and deliver the next one late. At tick 120 the
        // host must wait, then recover all three inputs from a single resend.
        match tick {
            118 => (),
            119 => late = guest,
            120 => {
                let before = clocks[0].tick();
                assert!(clocks[0].advance(time).is_none());
                assert_eq!(clocks[0].tick(), before);
                assert_eq!(clocks[0].awaited().collect::<Vec<_>>(), [places[1]]);
                assert_eq!(peers[0].receive(&guest, places[1], &mut clocks[0])?, 3);
                assert_eq!(peers[0].receive(&late, places[1], &mut clocks[0])?, 0);
            }
            _ => {
                peers[0].receive(&guest, places[1], &mut clocks[0])?;
            }
        }
        for i in [1, 0] {
            let played = clocks[i]
                .advance(time + Duration::from_millis(1))
                .context("Inputs missing")?;
            let commands = places.map(|p| read(&played[&p]));
            let battle = &mut battles[i];
            let units: Vec<_> = battle
                .units()
                .filter(|(_, u)| u.spawn().mind.is_none())
                .map(|(id, u)| (id, u.state().team as usize))
                .collect();
            if tick == 1 {
                assert_eq!(units.len(), 2);
            }
            battle.advance(|id| {
                units
                    .iter()
                    .find(|(unit, _)| *unit == id)
                    .map(|&(_, team)| commands[team])
                    .unwrap_or_default()
            })?;
            assert_eq!(clocks[i].tick(), tick);
            if tick % 120 == 0 {
                let state = StateDigest {
                    tick,
                    digest: battle.digest(),
                };
                watches[i].tell(state)?;
                watches[1 - i].hear(places[i], state)?;
            }
        }
    }
    assert!(
        peers
            .iter()
            .all(|peer| peer.incoming.count() == 600 && peer.outgoing.kept() == 1)
    );
    assert_eq!(battles[0].digest(), battles[1].digest());
    Ok(())
}
