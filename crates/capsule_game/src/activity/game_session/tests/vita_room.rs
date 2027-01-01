//! Replays a private input trace made by the Vita host test through the
//! desktop session, including its own screen, cameras and sound decisions.
use std::sync::Arc;

use anyhow::{Context as _, Result, ensure};
use capsule_content::definition::{audio::SoundName, battle::BattlePlan};
use capsule_content::library::VoiceLengths;
use capsule_network::{
    account::PublicKey,
    exchange::InputFrame,
    message::{GamePast, InputLog},
    room::{PlacePast, RoomPlace},
};
use capsule_screen::board::SoundOrder;
use capsule_screen::player::ScreenOpening;
use capsule_session::{RoomContent, RoomPast};
use capsule_simulation::battle::UnitThreads;
use rhai::Dynamic;

use crate::activity::{FirstActivity, GameSession, SessionPast, SessionSetup, SharedGame};
use crate::audio::GameSounds;
use crate::battle::BattleSetup;
use crate::input::ControlPorts;
use crate::online::PlayerTick;
use crate::tested_discs::{discs, library};
use crate::tested_graphics::painter;

type ComparedTick = ([Vec<u8>; 2], u64, u64);
type Trace = (u64, BattlePlan, VoiceLengths, Vec<u8>, Vec<ComparedTick>);

#[test]
#[ignore = "requires CAPSULE_TEST_DISCS and a CAPSULE_ROOM_TRACE from capsule_vita"]
fn vita_duel_matches_the_desktop_session() -> Result<()> {
    replay(None)
}

#[test]
#[ignore = "requires CAPSULE_TEST_DISCS, CAPSULE_ROOM_TRACE and a new CAPSULE_ROOM_PAST file"]
fn desktop_exports_a_running_duel_for_vita() -> Result<()> {
    let path = std::env::var_os("CAPSULE_ROOM_PAST").context("Room past")?;
    replay(Some(std::path::Path::new(&path)))
}

fn replay(export: Option<&std::path::Path>) -> Result<()> {
    let path = std::env::var_os("CAPSULE_ROOM_TRACE").context("Room trace")?;
    let (seed, plan, voices, arguments, ticks): Trace = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(ticks.len() == 600, "Expected the complete duel");
    let editions = discs();
    ensure!(!editions.is_empty(), "Missing test discs");
    for (number, disc) in editions.into_iter().enumerate() {
        let mut content = library(&disc)?;
        let edition = content.assets.disc().image.game_id().to_owned();
        voices.give(&mut content);
        let mut opening = ScreenOpening::new("online_battle".parse()?, seed);
        opening.arguments = serde_json::from_slice::<Dynamic>(&arguments)?
            .try_cast()
            .context("Screen arguments")?;
        if export.is_some() {
            // A previous screen has run. The two clocks do not have to
            // agree and the voice RNG has its own independent history.
            opening.clock = 731.into();
            opening.names.give(0, "Host".into());
            opening.names.give(1, "Guest".into());
            opening.saved.guest.set("choice".into(), Dynamic::from_int(17));
        }
        let past = SessionPast::before(&opening, Some(&plan), None);
        let setup = SessionSetup {
            battle: BattleSetup::first(&content)?,
            first: FirstActivity::Past(Box::new(past.clone())),
            saved: opening.saved,
            save_files: None,
            seed,
            threads: UnitThreads::One,
            window: [960, 544],
            shared: Some(SharedGame::default()),
            library: Arc::new(content),
        };
        let painter = painter()?;
        let mut session = GameSession::new(setup, painter.scenes.models().clone())?;
        let voice_seed = if export.is_some() {
            seed.wrapping_add(93)
        } else {
            seed
        };
        let mut sounds = GameSounds::unheard(session.library().clone(), session.tick_rate(), voice_seed)?;
        let mut initial = None;
        let mut compared = Vec::new();
        if export.is_some() {
            sounds.obey(&SoundOrder::Voice {
                speaker: SoundName::Number(0),
                clip: SoundName::Number(134),
                shows_face: true,
            });
            for _ in 0..9 {
                sounds.advance([], session.tick_rate())?;
            }
            ensure!(!sounds.voices().is_empty(), "Expected an active recording");
            initial = Some(RoomPast::<PublicKey> {
                content: RoomContent {
                    edition: edition.clone(),
                    voices: voices.clone(),
                    gifts: vec![],
                    prizes: vec![],
                },
                session: past,
                sounds: sounds.past(),
            });
        }
        for (index, (packets, battle, digest)) in ticks.iter().enumerate() {
            let tick = index + 1;
            let mut controls = ControlPorts::default();
            let mut aims = Vec::new();
            for (port, bytes) in packets.iter().enumerate() {
                let input = PlayerTick::read(&bytes.clone().try_into()?);
                *controls.plug(port).context("Controller")? = input.state;
                aims.push(input.aim);
            }
            let mut inputs = session.inputs(&controls)?;
            for (seat, aim) in &mut inputs.aims {
                *aim = aims[seat.port().context("Expected one port per seat")?];
            }
            session.advance(&inputs)?;
            let _ = session.take_rumbles();
            sounds.advance(session.take_sounds(), session.tick_rate())?;
            session.tell_voices(&sounds.voices())?;
            let actual = session.battle().context("Battle ended early")?.battle().digest();
            if export.is_some() {
                compared.push((actual, session.digest()));
            } else {
                assert_eq!(actual, *battle, "{edition} battle at tick {tick}");
                assert_eq!(
                    session.digest(),
                    *digest,
                    "{edition} session at tick {tick}, voices {:?}",
                    sounds.voices()
                );
            }
            session.settle()?;
        }
        if let (Some(path), Some(past)) = (export, initial) {
            let bytes = archive(past, &ticks, &compared)?;
            if number == 0 {
                use std::io::Write;
                std::fs::File::create_new(path)?.write_all(&bytes)?;
            } else {
                let (_, _, other): Archive = postcard::from_bytes(&std::fs::read(path)?)?;
                ensure!(compared == other, "Desktop editions disagreed during catch-up");
            }
        }
        eprintln!(
            "{edition}: {} desktop ticks, digest {:016x}",
            ticks.len(),
            session.digest()
        );
    }
    Ok(())
}

// A private test envelope around the actual room and input-log messages.
type Archive = (GamePast, Vec<(RoomPlace, InputLog)>, Vec<(u64, u64)>);

fn archive(past: RoomPast<PublicKey>, ticks: &[ComparedTick], compared: &[(u64, u64)]) -> Result<Vec<u8>> {
    let mut game = GamePast {
        data: past.pack()?,
        tick: 913,
        seats: 4,
        places: Default::default(),
    };
    let mut logs = Vec::new();
    for (port, place) in RoomPlace::all().take(2).enumerate() {
        let given = 911 - port as u32;
        game.places.insert(place, PlacePast { given, quiet: 0 });
        let frames: Vec<InputFrame> = ticks
            .iter()
            .map(|(bytes, _, _)| bytes[port].clone().try_into())
            .collect::<Result<_, _>>()?;
        // Overlap a resend and the inputs immediately before the pause.
        for (start, end) in [(0, 150), (0, 150), (145, 280), (265, 600)] {
            logs.push((place, InputLog::pack(given + start as u32, &frames[start..end])?));
        }
    }
    Ok(postcard::to_allocvec(&(game, logs, compared))?)
}
