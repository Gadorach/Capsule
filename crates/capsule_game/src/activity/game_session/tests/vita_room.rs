//! Replays a private input trace made by the Vita host test through the
//! desktop session, including its own screen, cameras and sound decisions.
use std::sync::Arc;

use anyhow::{Context as _, Result, ensure};
use capsule_content::definition::battle::BattlePlan;
use capsule_content::library::VoiceLengths;
use capsule_screen::player::ScreenOpening;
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
    let path = std::env::var_os("CAPSULE_ROOM_TRACE").context("Room trace")?;
    let (seed, plan, voices, arguments, ticks): Trace = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(ticks.len() == 600, "Expected the complete duel");
    let editions = discs();
    ensure!(!editions.is_empty(), "Missing test discs");
    for disc in editions {
        let mut content = library(&disc)?;
        let edition = content.assets.disc().image.game_id().to_owned();
        voices.give(&mut content);
        let mut opening = ScreenOpening::new("online_battle".parse()?, seed);
        opening.arguments = serde_json::from_slice::<Dynamic>(&arguments)?
            .try_cast()
            .context("Screen arguments")?;
        let past = SessionPast::before(&opening, Some(&plan), None);
        let setup = SessionSetup {
            battle: BattleSetup::first(&content)?,
            first: FirstActivity::Past(Box::new(past)),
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
        let mut sounds = GameSounds::unheard(session.library().clone(), session.tick_rate(), seed)?;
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
            assert_eq!(actual, *battle, "{edition} battle at tick {tick}");
            assert_eq!(
                session.digest(),
                *digest,
                "{edition} session at tick {tick}, voices {:?}",
                sounds.voices()
            );
            session.settle()?;
        }
        eprintln!(
            "{edition}: {} Vita ticks matched desktop, digest {:016x}",
            ticks.len(),
            session.digest()
        );
    }
    Ok(())
}
