//! Local interoperability checks. Nothing here opens a socket or a room.
use crate::game::Game;
use anyhow::{Context, Result};
use capsule_network::{
    exchange::{GameExchange, InputBook, InputFrame, RunRequest},
    lockstep::{DigestWatch, InputDelay, Lockstep, PlacePlay},
    message::{self, HostUpdate, PeerUpdate, StateDigest},
    room::{GameNumber, RoomPlace},
};
use capsule_simulation::{
    angle::Heading,
    input::{UnitCommand, WrittenTick},
};
use glam::Vec2;
use std::time::{Duration, Instant};

#[cfg(feature = "preview")]
mod forces;

// The Vita has no screen runtime. Keep the room's named save parts as JSON
// in this local test; never read an actual player's saved Story.
type Offer = capsule_network::room::RoomOffer<
    capsule_content::library::VoiceLengths,
    std::collections::BTreeMap<String, serde_json::Value>,
>;
#[test]
#[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
fn voice_timings_match_desktop_and_round_trip_between_editions() -> Result<()> {
    use capsule_audio::stream::recording_length;
    use capsule_content::library::{ContentLibrary, VoiceLengths};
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
    let bring = |lib: &ContentLibrary, voices: VoiceLengths, seed: u64| -> Result<Offer> {
        let message = Offer {
            seed,
            edition: lib.assets.disc().image.game_id().to_owned(),
            voices,
            saved: Default::default(),
            gifts: vec![],
            prizes: vec![],
            note: Default::default(),
        }
        .pack()?;
        Ok(Offer::unpack(&message)?)
    };
    let local = bring(&vita, own.clone(), 284_857_219)?;
    assert!(
        local.voices == desktop,
        "Vita and desktop disagree on clip durations"
    );
    let peer = std::env::var_os("CAPSULE_PEER_DISC").map_or_else(
        || bring(&vita, desktop, 31_330_681),
        |disc| -> Result<_> {
            let other = ContentLibrary::load(&crate::paths(disc.into(), "../../content"))?;
            bring(&other, measure(&other), 31_330_681)
        },
    )?;
    let host = RoomPlace::HOST;
    let guest = RoomPlace::try_from(1)?;
    let agree = |a: &Offer, b: &Offer| -> Result<VoiceLengths> {
        let room = Offer::agree([(guest, b), (host, a)], VoiceLengths::longest)?;
        assert_eq!(room.seed, a.seed);
        assert_eq!(room.edition, a.edition);
        assert!(room.gifts.is_empty());
        Ok(room.voices)
    };
    let agreed = agree(&local, &peer)?;
    assert!(agreed == agree(&peer, &local)?, "Voice timing depends on host");
    assert!(agreed == own.clone().longest(&peer.voices)?);
    let missing = bring(&vita, VoiceLengths::default(), 0)?;
    assert!(Offer::agree([(host, &local), (guest, &missing)], VoiceLengths::longest).is_err());
    eprintln!(
        "Room offers: {} and {}, both host orders",
        local.edition, peer.edition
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

// The local relay holds a book per player. Both clients use RunningGame's
// actual exchange, including the client whose computer hosts the room.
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

fn relay(books: &mut [RelayBook; 2], from: usize, game: GameNumber, bytes: &[u8]) -> Result<usize> {
    let PeerUpdate::Guest(update) = message::read(bytes)? else {
        anyhow::bail!("Expected guest packet")
    };
    assert_eq!(update.game, game);
    let other = &mut books[1 - from];
    other.acknowledged = other.acknowledged.max(update.heard[1 - from]);
    other.inputs.forget_before(other.acknowledged);
    let own = &mut books[from];
    let frames = own.inputs.receive(update.own.into_ticks());
    own.inputs.check_lead(own.acknowledged)?;
    Ok(frames.len())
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
    // Use a fixed screen fixture until the Vita runs the multiplayer
    // screen scripts. The second client receives it through JSON, like a
    // late arrival. Only the battle and lockstep clock advance in this test.
    let setup = serde_json::json!({
        "setup": { "players": [{"name": "Kou"}, {"name": "Mana"}],
                   "battles": 1, "rounds": 3, "wins": [0, 0] }
    });
    let opening: rhai::Dynamic = serde_json::from_value(setup)?;
    let remote: rhai::Dynamic = serde_json::from_slice(&serde_json::to_vec(&opening)?)?;
    let openings = [opening, remote].map(|value| value.cast::<rhai::Map>());
    let voices = [1, 2].map(|mouth| {
        serde_json::from_value::<rhai::Dynamic>(serde_json::json!([{
            "speaker": 3, "channel": 0, "number": 1, "unit": 0,
            "shows_face": true, "mouth": mouth
        }]))
        .unwrap()
    });
    let places = [RoomPlace::HOST, RoomPlace::try_from(1)?];
    let delay = InputDelay::new(Duration::ZERO, 60);
    let mut clocks = [0, 1].map(|i| Lockstep::new(places[i], [places[1 - i]], delay));
    let mut watches = [DigestWatch::default(), DigestWatch::default()];
    let now = Instant::now();
    let number = GameNumber::default().next();
    let mut peers = [GameExchange::default(), GameExchange::default()];
    let mut books = [RelayBook::default(), RelayBook::default()];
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
                peers[i].play(frame)?;
            }
        }
        let packet = |peer: &mut GameExchange| -> Result<_> {
            let update = peer
                .update(number, time.duration_since(now))
                .context("Missing client update")?;
            Ok(message::written(&PeerUpdate::Guest(update))?)
        };
        let host = packet(&mut peers[0])?;
        let guest = packet(&mut peers[1])?;
        relay(&mut books, 0, number, &host)?;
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
                assert_eq!(relay(&mut books, 1, number, &guest)?, 3);
                assert_eq!(relay(&mut books, 1, number, &late)?, 0);
            }
            _ => {
                relay(&mut books, 1, number, &guest)?;
            }
        }
        for i in [1, 0] {
            let heard = books[i].inputs.count();
            let bytes = books[1 - i].packet(number, places[1 - i], heard)?;
            let PeerUpdate::Host(update) = message::read(&bytes)? else {
                anyhow::bail!("Expected host packet")
            };
            if i == 1 && tick == 239 {
                continue;
            }
            let received = peers[i].receive(number, update.clone());
            assert!(peers[i].receive(number, update).is_empty());
            if i == 1 && tick == 240 {
                assert_eq!(received[0].1.len(), 2);
            }
            for (place, frames) in received {
                clocks[i].receive(place, frames);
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
                    digest: capsule_simulation::script::SessionDigest::running(
                        seed,
                        clocks[i].tick(),
                        [("online_battle", &openings[i])],
                        Some((71, voices[i].clone())),
                        Some(battle.digest()),
                    ),
                };
                watches[i].tell(state)?;
                watches[1 - i].hear(places[i], state)?;
            }
        }
    }
    assert!(
        books
            .iter()
            .all(|book| book.inputs.count() == 600 && book.inputs.kept() == 1)
    );
    assert_eq!(battles[0].digest(), battles[1].digest());
    Ok(())
}
