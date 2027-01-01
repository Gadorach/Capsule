//! Exercise a real burst with fixed controller inputs and no save access.
use super::*;
use crate::{audio::Audio, game::Match};

pub(super) fn mode() -> Option<bool> {
    match std::env::var("CAPSULE_CAPTURE").as_deref() {
        Ok("burst") => Some(true),
        Ok("burst_solo") => Some(false),
        _ => None,
    }
}

pub(super) fn deploy(game: &Game, mut choice: Selection, paired: bool) -> Result<Match> {
    let seed = 284857219;
    choice.mission.context("Burst preview needs CAPSULE_MISSION")?;
    choice.player = game
        .roster
        .iter()
        .position(|id| id.as_str() == "pl062a")
        .context("G BLACK")?;
    choice.reserves = [Some(choice.player); 2];
    let mut plan = game.setup(choice, seed)?;
    if paired {
        let players = &mut plan.teams[0].commanders;
        let squad = players[0].squad.clone();
        let partner = players.get_mut(1).context("No partner slot")?;
        partner.squad = squad;
        partner.commander = Some("commander_02".parse()?);
    }
    game.deploy(plan, seed, true)
}

pub(super) fn capture(
    game: &Game,
    scene: &mut Match,
    audio: Audio<'_>,
    world: &mut World,
    ui: &mut Ui,
    paired: bool,
) -> Result<bool> {
    let lib = &game.library;
    let (_, result) = audio.during_battle(
        lib,
        scene.battle.rules().definition().sounds.voices,
        scene.commanders_speak,
        scene.voice_seed,
        |audio| {
            let mut frame = Frame::default();
            let mut history = Default::default();
            let mut first = None;
            for tick in 0..9200 {
                scene.tick(UnitCommand {
                    burst: tick % 5 == 0,
                    attack: tick % 20 < 5,
                    special: tick % 97 < 4,
                    stick: stick(127, 32),
                    ..Default::default()
                })?;
                audio.tick(scene);
                frame.capture(scene, &mut history);
                frame.portraits = audio.portraits();
                frame.faces = audio.faces();
                if first.is_none() && frame.portraits[0].is_some() {
                    first = Some(tick);
                    checkpoint!("Burst at {}: {:?}", tick + 1, frame.portraits);
                }
                if let Some(start) = first {
                    let age = tick - start;
                    let expected = if age < 47 {
                        [Some(0), paired.then_some(2)]
                    } else {
                        [None, None]
                    };
                    ensure!(
                        frame.portraits.map(|p| p.map(|p| p.number)) == expected,
                        "Unexpected portraits at {age}"
                    );
                    if matches!(age, 4 | 16 | 40 | 46 | 60) {
                        world.load_visible(&frame, lib)?;
                        ui.begin();
                        world.draw(&frame);
                        screenshot(ui, &format!("burst-{age}.ppm"))?;
                        ui.finish();
                    }
                    if age == 60 {
                        return Ok(false);
                    }
                }
                if scene.battle.outcome().is_some() {
                    break;
                }
            }
            anyhow::bail!("Mission ended without a complete player burst")
        },
    );
    result
}
