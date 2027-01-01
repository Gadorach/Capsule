//! Hand off the battle from the simulation pool once the final frame has
//! been presented. Only the ending now advances it, with no player input.
use super::*;
use crate::audio::waves::verdict::{Dialogue, Speakers};
use crate::{audio::Audio, game::Match, render::results::Results};
use capsule_simulation::{
    angle::Heading,
    battle::{Battle, UnitThreads},
    unit::UnitId,
};
use glam::{Vec3, Vec3Swizzles};

const BLOW: u32 = 90 + 30;
const SLOW: u32 = BLOW + 60;
const USUAL: u32 = SLOW + 60;
const STRIKER: u32 = USUAL + 60;

fn shot(battle: &Battle, victim: UnitId, striker: Option<UnitId>) -> Result<(Vec3, Vec3)> {
    let unit = battle.unit(victim).context("Last fighter")?;
    let state = unit.state();
    let borg = &unit.profile().borg;
    let focus = state.position + Vec3::Y * borg.camera.height * 0.5;
    let direction = striker
        .and_then(|id| battle.unit(id))
        .map(|u| (u.state().position - state.position).xz())
        .filter(|d| d.length() > 0.001)
        .map(Heading::of)
        .unwrap_or(state.facing);
    Ok((
        focus + direction.turned(90.).vector() * borg.body.height * borg.body.scale * 3.4510527,
        focus,
    ))
}

fn orbit(frame: &mut Frame, battle: &Battle, id: UnitId, age: u32) {
    let Some(unit) = battle.unit(id) else { return };
    let view = unit.profile().borg.camera.end;
    let t = (age as f32 / 60.).min(1.);
    let rest = 0.92f32.powf(age as f32);
    let radius = view.start_distance * (1. - t) + view.end_distance * 0.5 * t;
    let turn = if view.sides[0] < 0. { 168.75 } else { -168.75 };
    let forward = unit.state().facing.turned(view.sides[0] + turn * rest);
    frame.focus = unit.state().position + Vec3::Y * view.height * 0.8;
    frame.eye =
        unit.state().position + forward.vector() * radius.max(60.) + Vec3::Y * view.height * (0.5 + rest);
}

pub(super) fn show(
    game: &Game,
    scene: &mut Match,
    speakers: Option<Speakers>,
    world: &mut World,
    audio: &mut Audio<'_>,
    pad: &mut Pad,
    ui: &mut Ui,
    mut frame: Frame,
) -> Result<bool> {
    let battle = &mut scene.battle;
    let outcome = battle.outcome().context("Unfinished battle")?;
    let won = outcome == BattleOutcome::Won(0);
    let player = battle
        .units()
        .find(|(_, u)| u.spawn().mind.is_none() && u.state().team == 0)
        .or_else(|| battle.units().find(|(_, u)| u.state().team == 0))
        .map(|(id, _)| id)
        .context("Player slot")?;
    let tally = *battle.tally(player).context("Missing battle tally")?;
    let blow = battle.last_blow();
    let victim = blow.map_or(player, |b| b.victim);
    let striker = blow
        .and_then(|b| b.striker)
        .filter(|&id| id != victim && battle.unit(id).is_some_and(|u| u.is_fighting()));
    let (mut eye, mut focus) = shot(battle, victim, blow.and_then(|b| b.striker))?;
    let mut destination = None;
    let mut end = STRIKER + if striker.is_some() { 120 } else { 0 };
    battle.set_played(false);
    battle.set_threads(UnitThreads::One);
    audio.send(crate::audio::Cue::Finish);
    audio.sound(0x76);
    let mut dialogue = Dialogue::last_words(&game.library, won && speakers.is_some(), battle);
    let mut history = Default::default();
    let mut board = None;
    let mut leave = None;
    let mut fade = None;
    let mut last_press = 0;
    checkpoint!("Battle result: {outcome:?}");
    // The display loop already presented the collision frame. Keep its
    // damage gauges, trails and camera through the hold instead of rebuilding
    // them from empty histories on the very next refresh.
    let mut tick = 1;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        let accept = pad.pressed & (CROSS | START) != 0;
        if tick >= BLOW && tick < end && accept {
            end = tick;
        }
        if tick == BLOW {
            audio.music(&game.library, if won { 16 } else { 17 }, 1.);
        }
        if tick == end {
            scene.battle.celebrate();
            board = Some(Results::new(&game.library, tally, outcome, speakers.as_ref())?);
            if let Some(speakers) = &speakers {
                dialogue.results(&game.library, speakers, won, scene.voice_seed);
            }
        }
        let age = tick.saturating_sub(end);
        // While the final enemy speaks the camera and simulation stay on the
        // blow. Confirm can still jump straight to the results.
        let waiting = if tick >= SLOW || board.is_some() {
            let spoken = dialogue.advance(audio);
            tick == SLOW && board.is_none() && !spoken
        } else {
            false
        };
        if !waiting
            && (tick >= end
                || (SLOW..USUAL).contains(&tick) && tick % 4 == 0
                || (USUAL..STRIKER).contains(&tick))
        {
            scene.tick(UnitCommand::default())?;
            frame.capture(scene, &mut history);
            world.load_visible(&frame, &game.library)?;
        }
        ui.begin();
        if let Some(results) = &mut board {
            let orbit_id = if scene.battle.unit(player).is_some_and(|u| u.state().is_gone) {
                striker.unwrap_or(player)
            } else {
                player
            };
            orbit(&mut frame, &scene.battle, orbit_id, age);
            frame.follow_focus(&scene.battle);
            world.draw_view(&frame, false);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            let accept = accept
                || matches!(
                    std::env::var("CAPSULE_CAPTURE").as_deref(),
                    Ok("finish" | "loss" | "stairs")
                ) && (age == 95 || age == 122 && leave.is_none());
            if age >= 74 && accept && fade.is_none() {
                last_press = age;
                audio.sound(122);
                if leave.is_some() {
                    fade = Some(age);
                } else if results.answer(age) {
                    dialogue.answer();
                } else {
                    leave = Some(age);
                }
            }
            if age - last_press >= 1800 && fade.is_none() {
                fade = Some(age);
            }
            results.draw(ui, age, leave.map_or(0, |t| age - t + 1));
            if let Some(t) = fade {
                if t == age {
                    audio.fade();
                }
                ui.rect([0., 0., 960., 544.], [0, 0, 0, ((age - t) * 8).min(255) as u8]);
                if age - t >= 32 {
                    ui.finish();
                    return Ok(true);
                }
            }
        } else if tick < BLOW {
            frame
                .panel
                .finish(&scene.battle, scene.player(), scene.view, tick);
            world.draw(&frame);
        } else {
            if tick < STRIKER {
                focus = focus.lerp(shot(&scene.battle, victim, striker)?.1, 0.2);
            } else if let Some(unit) = striker.and_then(|id| scene.battle.unit(id)) {
                let target = unit.state().position + Vec3::Y * unit.profile().borg.camera.height * 0.7;
                // Desktop BlowCamera travels to the old focus over 40 frames,
                // then eases toward the striker. Keep the endpoint fixed.
                let borg = &unit.profile().borg;
                let nearest = borg.camera.minimum_distance;
                let age = tick - STRIKER;
                if age < 40 {
                    let end = destination.get_or_insert_with(|| {
                        let way = focus - target;
                        if way.length() < nearest {
                            target + way.normalize_or_zero() * nearest
                        } else {
                            focus
                        }
                    });
                    let share = 1. / (40 - age) as f32;
                    eye = eye.lerp(*end, share);
                    focus = focus.lerp(target, share);
                } else {
                    focus = target;
                    let to = (eye - focus).normalize_or_zero() * nearest;
                    eye = eye.lerp(focus + to, 0.2);
                }
                let floor =
                    scene
                        .battle
                        .arena()
                        .floor_at(eye.x, eye.z, eye.y + borg.body.height * borg.body.scale);
                eye.y = eye.y.max(floor.height + 20.);
            }
            frame.eye = eye;
            frame.focus = focus;
            frame.follow_focus(&scene.battle);
            world.draw_view(&frame, false);
            let height = 60. * ((tick - BLOW) as f32 / 8.).min(1.);
            for y in [0., 544. - height] {
                ui.rect([0., y, 960., height], [0, 0, 0, 205]);
            }
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(
            std::env::var("CAPSULE_CAPTURE").as_deref(),
            Ok("finish" | "loss" | "stairs")
        ) {
            if matches!(tick, 15 | 125 | 212 | 285 | 371) || matches!(age, 42 | 86 | 115 | 158) {
                screenshot(ui, &format!("end-{tick}.ppm"))?;
            }
            if age == 159 {
                return Ok(true);
            }
        }
        ui.finish();
        if !waiting {
            tick += 1;
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn preview(scene: &mut Match) -> Result<Frame> {
    let idle = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("loss");
    let mut frame = Frame::default();
    let mut history = Default::default();
    // Reproduce the low, side-on stair view from the original regression.
    if std::env::var("CAPSULE_CAPTURE").as_deref() != Ok("stairs") {
        scene.begin_opening(false);
    }
    for i in 0..5400 {
        scene.tick(if idle {
            UnitCommand::default()
        } else {
            UnitCommand {
                attack: i % 20 < 5,
                special: i % 120 < 4,
                jump: i % 180 < 12,
                stick: stick(127, 32),
                ..Default::default()
            }
        })?;
        frame.capture(scene, &mut history);
        if scene.battle.outcome().is_some() {
            return Ok(frame);
        }
    }
    anyhow::bail!("Preview did not finish")
}
