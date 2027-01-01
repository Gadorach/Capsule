//! Local interoperability checks. Nothing here opens a socket or a room.
use crate::game::Game;
use anyhow::{Context, Result};
use capsule_network::{
    exchange::InputFrame,
    lockstep::{DigestWatch, PlacePlay},
    message::StateDigest,
    room::RoomPlace,
};
use capsule_simulation::{
    angle::Heading,
    input::{UnitCommand, WrittenTick},
};
use glam::Vec2;

#[cfg(feature = "preview")]
mod forces;

// Keep the room's named save parts as JSON in this codec test; never read
// an actual player's saved Story.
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
    use crate::room::{self, Duel};
    use capsule_content::library::{ContentLibrary, VoiceLengths};
    use capsule_screen::shelf::SceneShelf;
    use std::sync::Arc;
    let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
    let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
    let peer = std::env::var_os("CAPSULE_PEER_DISC").unwrap_or_else(|| disc.clone());
    let mut game = Game::load(
        crate::paths(disc.into(), "../../content"),
        std::path::Path::new(&cache),
    )?;
    let mut desktop = ContentLibrary::load(&crate::paths(peer.into(), "../../content"))?;
    let measure = |lib: &ContentLibrary| {
        VoiceLengths::measure(lib, |name| {
            capsule_audio::stream::recording_length(lib.assets.open(name).ok()?)
                .ok()
                .flatten()
        })
    };
    let lengths = measure(&game.library).longest(&measure(&desktop))?;
    lengths.give(Arc::get_mut(&mut game.library).unwrap());
    lengths.give(&mut desktop);
    let full = SceneShelf::new(Arc::new(desktop));
    let cached = room::shelf(&mut game, |_| Ok(()))?;
    let panel = &cached
        .library()
        .screens
        .values()
        .next()
        .context("Battle screen")?
        .scenes["panel_one"];
    let animation = cached.scene(panel)?;
    assert!(animation.model.meshes.is_empty() && animation.model.textures.is_empty());
    let original = cached.library().model::<capsule_model::scene::SceneFile>(panel)?;
    assert_eq!(animation.pieces, original.pieces);
    assert_eq!(animation.model.lights, original.model.lights);
    drop(original);
    let seed = room::SEED;
    let (plan, deployment) = room::plan(&game)?;
    let opening = room::arguments()?;
    let data = serde_json::to_vec(&rhai::Dynamic::from_map(opening.clone()))?;
    let remote = serde_json::from_slice::<rhai::Dynamic>(&data)?.cast::<rhai::Map>();
    let mut battles = [
        Duel::open(
            &full,
            game.deploy(plan.clone(), deployment, false)?,
            0,
            seed,
            opening,
        )?,
        Duel::open(
            &cached,
            game.deploy(plan.clone(), deployment, true)?,
            1,
            seed,
            remote,
        )?,
    ];
    let output = std::env::var_os("CAPSULE_ROOM_TRACE");
    let mut trace = Vec::new();
    assert_eq!(battles[0].digest(), battles[1].digest());
    let mut frozen = None;
    let places = [RoomPlace::HOST, RoomPlace::try_from(1)?];
    let mut pair = room::local::Pair::new()?;
    let mut watches = [DigestWatch::default(), DigestWatch::default()];
    for tick in 1..=room::TICKS {
        for (i, commands) in pair.next(tick)?.into_iter().enumerate() {
            let battle = &mut battles[i];
            let bytes = if output.is_some() && i == 1 {
                Some([
                    postcard::to_allocvec(&commands[0])?,
                    postcard::to_allocvec(&commands[1])?,
                ])
            } else {
                None
            };
            assert!(
                battle.advance(commands)?.is_none(),
                "unexpected screen change at {tick}"
            );
            assert_eq!(battle.ticks(), tick);
            if matches!(tick, 120 | 450) {
                let scene = &battle.scene;
                let id = scene.player().context("Local player")?;
                let unit = scene.battle.unit(id).context("Local fighter")?;
                assert_eq!(unit.state().team, i, "Wrong seat at {tick}");
                let mut frame = crate::pipeline::Frame::default();
                frame.capture(scene, &mut Default::default());
                let sight = frame.sight.context("Local visibility")?;
                assert_eq!(sight.player, unit.target_point());
                assert_eq!(frame.panel.health.value, unit.state().health as u32);
                let enemy = unit
                    .state()
                    .target
                    .and_then(|t| t.as_unit())
                    .and_then(|target| scene.battle.unit(target));
                assert_eq!(sight.enemy, enemy.map(|u| u.target_point()));
            }
            if let Some(bytes) = bytes {
                trace.push((bytes, battle.scene.battle.digest(), battle.digest()));
            }
            if tick == 260 {
                assert_eq!(battle.pause(), Some((18, 1, 0)));
            } else if tick == 280 {
                assert_eq!(battle.pause(), Some((38, 1, 1)));
            } else if tick == 300 {
                assert_eq!(battle.pause(), None);
            }
            if tick % 120 == 0 {
                let state = StateDigest {
                    tick,
                    digest: battle.digest(),
                };
                watches[i].tell(state)?;
                watches[1 - i].hear(places[i], state)?;
            }
        }
        assert_eq!(battles[0].digest(), battles[1].digest(), "session at {tick}");
        let simulation = battles[0].scene.battle.digest();
        if tick == 260 {
            frozen = Some(simulation);
        }
        if tick == 280 {
            assert_eq!(frozen, Some(simulation));
        }
        if tick == 300 {
            assert_ne!(frozen, Some(simulation));
        }
    }
    assert_eq!(battles[0].digest(), battles[1].digest());
    for duel in &battles {
        eprintln!(
            "Duel: {} ticks, {} advancing, {} paused, {} speaking, {:016x}",
            duel.ticks(),
            duel.advances,
            duel.pauses,
            duel.speaking,
            duel.digest()
        );
        assert_eq!(duel.pauses, 45);
        assert_eq!(duel.advances, room::TICKS - 45);
        assert!(duel.speaking > 0, "The room did not exercise voice timing");
    }
    assert!(Arc::ptr_eq(&animation, &cached.scene(panel)?));
    if let Some(path) = output {
        // One synthetic match, no save data or media. Never overwrite a
        // file named by the environment.
        let file = std::fs::File::create_new(path)?;
        let mut output = std::io::BufWriter::new(file);
        serde_json::to_writer(&mut output, &(seed, plan, lengths, data, trace))?;
        std::io::Write::flush(&mut output)?;
    }
    Ok(())
}
