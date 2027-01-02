//! Only the simulation owns Battle. The display thread owns all GL resources.
//! A single pending snapshot can be replaced while the display is busy.
use crate::visuals::{History, Visuals};
use crate::{
    audio::Audio,
    diagnostics::{Simulation, micros},
    game::Match,
};
use anyhow::{Context, Result};
use capsule_content::asset::AssetReference;
use capsule_simulation::{
    battle::{BattleOutcome, UnitThreads},
    input::UnitCommand,
};
use glam::{Affine3A, Vec3};
use std::{
    sync::{Condvar, Mutex},
    time::Duration,
};
pub mod panel;

pub struct Fighter {
    pub appearance: Option<AssetReference>,
    pub joints: Vec<Affine3A>,
    pub held: Vec<usize>,
    pub copies: Vec<capsule_model::skeleton::PartCopy>,
}

impl Fighter {
    pub fn set_pose(&mut self, pose: &capsule_model::skeleton::Pose, held: &[usize]) {
        self.joints.clear();
        self.joints.extend_from_slice(pose.joints());
        self.held.clear();
        self.held.extend_from_slice(held);
        // Each additional occurrence has its own animated joint range.
        // Reuse both the outer vector and the individual joint buffers.
        self.copies.truncate(pose.copies().len());
        for (index, copy) in pose.copies().iter().enumerate() {
            if let Some(out) = self.copies.get_mut(index) {
                out.part = copy.part;
                out.copy = copy.copy;
                out.first_joint = copy.first_joint;
                out.joints.clone_from(&copy.joints);
            } else {
                self.copies.push(copy.clone());
            }
        }
    }
}

#[derive(Default)]
pub struct Frame {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub opening: crate::game::Opening,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub faces: [Option<crate::audio::waves::Face>; 2],
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub portraits: [Option<crate::burst::Portrait>; 2],
    pub focus: Vec3,
    pub eye: Vec3,
    pub sight: Option<Sight>,
    pub under_floor: bool,
    pub panel: panel::Panel,
    pub target_commander: Option<capsule_content::definition::common::DefinitionId>,
    pub units: Vec<Fighter>,
    pub obstacles: Vec<(usize, Affine3A, Option<Affine3A>)>,
    pub shots: usize,
    #[cfg(vita_debugger)]
    pub hits: usize,
    pub arrivals: usize,
    #[cfg(vita_debugger)]
    pub decisions: [u32; 5],
    pub visuals: Visuals,
    pub outcome: Option<BattleOutcome>,
    pub timing: Simulation,
    pub work_us: u64,
    pub idle_ai: usize,
    pub steering_ai: usize,
    pub frozen: bool,
    pub negative: bool,
}

// Only the fighter this viewport follows can extend its sight line.
#[derive(Clone, Copy)]
pub struct Sight {
    pub player: Vec3,
    pub enemy: Option<Vec3>,
    pub reach: f32,
}

impl Frame {
    /// A camera holding a fixed focus has no fighter lock to extend it.
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn follow_focus(&mut self, battle: &capsule_simulation::battle::Battle) {
        self.under_floor = battle.arena().is_under(self.eye);
        self.sight = Some(Sight {
            player: self.focus,
            enemy: None,
            reach: 0.,
        });
    }

    pub(crate) fn capture(&mut self, scene: &Match, history: &mut History) {
        #[cfg(any(target_os = "vita", feature = "preview"))]
        {
            self.opening = scene.opening;
        }
        let battle = &scene.battle;
        self.focus = scene.camera.focus;
        self.eye = scene.camera.eye;
        let player = scene.player();
        #[cfg(any(target_os = "vita", feature = "preview"))]
        let subject = match &scene.audience {
            Some(audience) => audience.subject(),
            None => player,
        };
        #[cfg(not(any(target_os = "vita", feature = "preview")))]
        let subject = player;
        self.sight = subject.and_then(|id| {
            let unit = battle.unit(id)?;
            let state = unit.state();
            let enemy = state
                .target
                .and_then(|t| t.as_unit())
                .and_then(|id| battle.unit(id))
                .filter(|u| u.state().team != state.team && u.is_fighting())
                .map(|u| u.target_point());
            Some(Sight {
                player: unit.target_point(),
                enemy,
                reach: (unit.profile().borg.body.height * state.size * 3.5).clamp(350., 1400.),
            })
        });
        // A roving shot can hold its last picture between subjects. Keep
        // checking the eye and focus, without borrowing another CPU's lock.
        #[cfg(any(target_os = "vita", feature = "preview"))]
        if scene.audience.is_some() && self.sight.is_none() {
            self.sight = Some(Sight {
                player: self.focus,
                enemy: None,
                reach: 0.,
            });
        }
        self.under_floor = battle.arena().is_under(self.eye);
        // Marks are rebuilt each tick, so recycle this snapshot's storage
        // and only copy the counters that persist between ticks.
        history.panel.marks = std::mem::take(&mut self.panel.marks);
        history.panel.advance(battle, player, scene.view);
        let marks = std::mem::take(&mut history.panel.marks);
        self.panel.clone_from(&history.panel);
        self.panel.marks = marks;
        let commander = player
            .and_then(|id| battle.unit(id))
            .and_then(|unit| unit.state().target)
            .and_then(|target| target.as_unit())
            .and_then(|id| battle.unit(id))
            .and_then(|unit| unit.spawn().commander.as_ref());
        if self.target_commander.as_ref() != commander {
            self.target_commander = commander.cloned();
        }
        self.outcome = battle.outcome();
        self.timing = scene.timing;
        self.frozen = battle.stands_still() || battle.time_is_stopped();
        self.negative = battle.time_is_stopped() && battle.rules().definition().time_stop.is_negative;
        self.idle_ai = 0;
        self.steering_ai = 0;
        let mut count = 0;
        for (_, unit) in battle.units() {
            let state = unit.state();
            if state.is_gone {
                continue;
            }
            if count == self.units.len() {
                self.units.push(Fighter {
                    appearance: None,
                    joints: Vec::new(),
                    held: Vec::new(),
                    copies: Vec::new(),
                });
            }
            let out = &mut self.units[count];
            count += 1;
            let appearance = crate::game::appearance(unit);
            if out.appearance.as_ref() != appearance {
                out.appearance = appearance.cloned();
            }
            out.set_pose(&unit.pose().pose, &unit.pose().held_parts);
            if unit.spawn().mind.is_some() && unit.is_fighting() && state.arrival.is_none() {
                self.idle_ai += usize::from(state.last_movement.length_squared() < 0.01);
                self.steering_ai += usize::from(unit.input().moves);
            }
        }
        self.units.truncate(count);
        self.obstacles.clear();
        for (i, o) in battle
            .obstacles()
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_there())
        {
            self.obstacles.push((i, o.placement(1.), o.base_placement()));
        }
        self.shots = battle.projectiles().len();
        self.arrivals = battle
            .events()
            .iter()
            .filter(|e| matches!(e, capsule_simulation::battle::BattleEvent::Arrived { .. }))
            .count();
        #[cfg(vita_debugger)]
        {
            self.hits = battle.hits().len();
            self.decisions = scene.decisions;
        }
        self.visuals
            .capture(battle, self.eye, self.focus, self.timing.ticks, history);
    }
}

#[derive(Default)]
struct State {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    lesson: Option<crate::audio::Cue>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    menu_sounds: Vec<i64>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    menu_fade: Option<u32>,
    frame: Frame,
    ready: bool,
    stop: bool,
    paused: bool,
    parallel: bool,
    reset: bool,
    input: Input,
    failure: Option<anyhow::Error>,
}

// The display may poll a button down and up before the next simulation
// sample. Deliver that press once; retain the newest stick and held state.
#[derive(Default)]
struct Input {
    held: UnitCommand,
    pending: Option<UnitCommand>,
}

impl Input {
    fn submit(&mut self, command: UnitCommand) {
        self.held = command;
        let previous = self.pending.unwrap_or_default();
        self.pending = Some(UnitCommand {
            jump: command.jump || previous.jump,
            attack: command.attack || previous.attack,
            special: command.special || previous.special,
            burst: command.burst || previous.burst,
            next_target: command.next_target || previous.next_target,
            previous_target: command.previous_target || previous.previous_target,
            ally_target: command.ally_target || previous.ally_target,
            exchange: command.exchange || previous.exchange,
            next_reserve: command.next_reserve || previous.next_reserve,
            previous_reserve: command.previous_reserve || previous.previous_reserve,
            ..command
        });
    }
    fn sample(&mut self) -> UnitCommand {
        self.pending.take().unwrap_or(self.held)
    }

    #[cfg(any(target_os = "vita", feature = "preview"))]
    fn sample_opening(&mut self, opening: crate::game::Opening) -> UnitCommand {
        if opening == crate::game::Opening::Released {
            // A tap released during Ready must not be buffered into Fight.
            self.pending = None;
            self.held
        } else {
            self.sample()
        }
    }
}

#[derive(Default)]
pub struct Exchange {
    state: Mutex<State>,
    changed: Condvar,
}

impl Exchange {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn pause_sound(&self, sound: i64) {
        let mut state = self.state.lock().unwrap();
        debug_assert!(state.paused);
        if state.menu_sounds.len() < 8 {
            state.menu_sounds.push(sound);
        }
        self.changed.notify_all();
    }
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn pause_fade(&self, ticks: u32) {
        let mut state = self.state.lock().unwrap();
        debug_assert!(state.paused);
        state.menu_fade = Some(ticks);
        self.changed.notify_all();
    }
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub fn lesson_voice(&self, clip: crate::audio::Cue) {
        let mut state = self.state.lock().unwrap();
        debug_assert!(state.paused);
        state.lesson = Some(clip);
        self.changed.notify_all();
    }
    pub fn pause(&self, paused: bool, parallel: bool) {
        let mut state = self.state.lock().unwrap();
        state.paused = paused;
        state.parallel = parallel;
        state.reset = true;
        state.input = Input::default();
        self.changed.notify_all();
    }

    // Render consumes the newest frame. Work or asset I/O never holds this lock.
    pub fn next(&self, input: UnitCommand, out: &mut Frame) -> Result<()> {
        let mut s = self.state.lock().unwrap();
        s.input.submit(input);
        while !s.ready && s.failure.is_none() && !s.stop {
            s = self.changed.wait(s).unwrap();
        }
        if let Some(error) = s.failure.take() {
            return Err(error);
        }
        anyhow::ensure!(s.ready, "Simulation stopped unexpectedly");
        std::mem::swap(&mut s.frame, out);
        s.ready = false;
        Ok(())
    }

    fn publish(&self, frame: &mut Frame) {
        let mut s = self.state.lock().unwrap();
        std::mem::swap(&mut s.frame, frame);
        s.ready = true;
        self.changed.notify_all();
    }

    fn stop(&self) {
        self.state.lock().unwrap().stop = true;
        self.changed.notify_all();
    }

    fn simulate(&self, scene: &mut Match, audio: &mut Audio<'_>) -> Result<()> {
        let mut back = Frame::default();
        let mut history = History::default();
        let mut next = micros() * 60;
        let mut work = 0;
        let mut hushed = false;
        loop {
            let now = micros() * 60;
            if next > now {
                std::thread::sleep(Duration::from_micros((next - now).div_ceil(60)));
            }
            let (command, reset) = {
                let mut s = self.state.lock().unwrap();
                loop {
                    if s.paused != hushed {
                        hushed = s.paused;
                        drop(s);
                        audio.hush(hushed);
                        s = self.state.lock().unwrap();
                        continue;
                    }
                    #[cfg(any(target_os = "vita", feature = "preview"))]
                    if s.lesson.is_some() || !s.menu_sounds.is_empty() || s.menu_fade.is_some() {
                        let clip = s.lesson.take();
                        let sounds = std::mem::take(&mut s.menu_sounds);
                        let fade = s.menu_fade.take();
                        drop(s);
                        if let Some(clip) = clip {
                            audio.stop_speaking(false);
                            audio.send(clip);
                        }
                        for sound in sounds {
                            audio.sound(sound);
                        }
                        if let Some(ticks) = fade {
                            audio.fade_ticks(ticks);
                        }
                        s = self.state.lock().unwrap();
                        continue;
                    }
                    if !s.paused || s.stop {
                        break;
                    }
                    s = self.changed.wait(s).unwrap();
                }
                if s.stop {
                    return Ok(());
                }
                let reset = std::mem::take(&mut s.reset).then_some(s.parallel);
                #[cfg(any(target_os = "vita", feature = "preview"))]
                let command = s.input.sample_opening(scene.opening);
                #[cfg(not(any(target_os = "vita", feature = "preview")))]
                let command = s.input.sample();
                (command, reset)
            };
            if let Some(parallel) = reset {
                // The initial worker setup isn't a pause. A local opening
                // already supplies neutral input up to the pad handoff.
                #[cfg(any(target_os = "vita", feature = "preview"))]
                let starting = scene.timing.ticks == 0 && !scene.opening.playing();
                #[cfg(not(any(target_os = "vita", feature = "preview")))]
                let starting = false;
                if !starting {
                    scene.battle.forget_presses();
                }
                scene
                    .battle
                    .set_threads(if parallel && rayon::current_num_threads() == 3 {
                        UnitThreads::PairedAi
                    } else if parallel {
                        UnitThreads::Several
                    } else {
                        UnitThreads::One
                    });
                next = micros() * 60;
            }
            let started = micros();
            // Fixed 60 Hz, with no backlog after loading, suspension, or a slow tick.
            next = next.max((started * 60).saturating_sub(1_000_000)) + 1_000_000;
            scene.tick(command)?;
            #[cfg(any(target_os = "vita", feature = "preview"))]
            let hears = if let Some(watch) = &scene.audience {
                if scene.timing.ticks == watch.fade_at {
                    audio.fade_ticks(watch.fade);
                }
                scene.timing.ticks < watch.fade_at
            } else {
                true
            };
            #[cfg(not(any(target_os = "vita", feature = "preview")))]
            let hears = true;
            if hears {
                audio.tick(scene);
            }
            back.capture(scene, &mut history);
            #[cfg(any(target_os = "vita", feature = "preview"))]
            {
                back.faces = audio.faces();
                back.portraits = audio.portraits();
            }
            work += micros() - started;
            back.work_us = work;
            let over = back.outcome.is_some();
            // Publish the last fully faded frame, then stop the producer.
            // The display can still be flushing its battle log; ticks beyond
            // this point have no corresponding frame or camera sample.
            #[cfg(any(target_os = "vita", feature = "preview"))]
            let over = over
                || scene
                    .audience
                    .as_ref()
                    .is_some_and(|watch| scene.timing.ticks >= watch.fade_at + u64::from(watch.fade));
            self.publish(&mut back);
            if over {
                return Ok(());
            }
        }
    }
}

// Scope completion joins the simulation before the next match or audio teardown.
// Wake the other side even if the renderer fails while the game is paused.
struct Stop<'a>(&'a Exchange);
impl Drop for Stop<'_> {
    fn drop(&mut self) {
        self.0.stop();
    }
}

#[cfg(any(target_os = "vita", feature = "preview"))]
pub fn play<'a, T>(
    scene: &mut Match,
    audio: Audio<'a>,
    lib: &capsule_content::library::ContentLibrary,
    workers: usize,
    display: impl FnOnce(&Exchange, usize) -> Result<T>,
) -> Result<(Audio<'a>, T)> {
    let (audio, result) = audio.during_battle(
        lib,
        scene.battle.rules().definition().sounds.voices,
        scene.commanders_speak,
        scene.voice_seed,
        |audio| run(scene, audio, workers, display),
    );
    Ok((audio, result?))
}

pub fn run<T>(
    scene: &mut Match,
    audio: &mut Audio<'_>,
    workers: usize,
    display: impl FnOnce(&Exchange, usize) -> Result<T>,
) -> Result<T> {
    // Three user cores. Keep a second worker available for the pause
    // menu even when the fight starts in serial mode.
    let pool = (1..=workers.clamp(2, 3))
        .rev()
        .find_map(|count| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(count)
                .stack_size(3 * 1024 * 1024)
                .start_handler(crate::diagnostics::simulation_cpu)
                .build()
                .ok()
        })
        .context("Could not start simulation")?;
    let available = pool.current_num_threads();
    let exchange = Exchange::default();
    exchange.pause(false, workers > 1 && available > 1);
    pool.in_place_scope(|scope| {
        scope.spawn(|_| {
            let _stop = Stop(&exchange);
            if let Err(error) = exchange.simulate(scene, audio) {
                exchange.state.lock().unwrap().failure = Some(error);
            }
        });
        let _stop = Stop(&exchange);
        display(&exchange, available)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn fighter_projectiles_reuse_the_loaded_appearance() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let mut scene = game.start(game.defaults(), 1)?;
        let mut history = History::default();
        let mut frame = Frame::default();
        let mut shots = 0;
        for tick in 0..720 {
            // Longer than the idle scene timeout before the very first shot.
            scene.tick(UnitCommand {
                attack: tick >= 360 && tick % 25 < 4,
                ..Default::default()
            })?;
            frame.capture(&scene, &mut history);
            let player = scene
                .player()
                .and_then(|id| scene.battle.unit(id))
                .context("player")?;
            let key = crate::game::appearance(player).context("appearance")?;
            assert!(
                frame
                    .units
                    .iter()
                    .any(|unit| unit.appearance.as_ref() == Some(key))
            );
            let art = scene.models.get(key).context("fighter was not preloaded")?;
            let visuals = &frame.visuals;
            for piece in &visuals.pieces[..visuals.decorative_from] {
                if &visuals.files[piece.source] == key {
                    assert!(piece.index.is_some_and(|i| i < art.pieces.len()));
                    shots += 1;
                }
            }
            if shots > 0 {
                break;
            }
        }
        assert!(shots > 0);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn g_black_beams_and_jets_and_gatling_rounds_reach_the_display() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        for player in ["pl062a", "pl0102"] {
            let mut choice = game.defaults();
            choice.mission = Some(0);
            choice.player = game
                .roster
                .iter()
                .position(|id| id.as_str() == player)
                .context("fighter")?;
            let mut scene = game.start(choice, 284_857_219)?;
            let mut history = History::default();
            let mut frame = Frame::default();
            let (mut jets, mut beams, mut peak, mut particles) = (0, 0, 0, 0);
            for tick in 0..1200 {
                scene.tick(crate::barrage_command(tick))?;
                frame.capture(&scene, &mut history);
                let v = &frame.visuals;
                jets += v.jets;
                beams += v.beams;
                particles += v.pieces.len() - v.decorative_from;
                peak = peak.max(frame.shots);
                assert!(
                    v.pieces
                        .iter()
                        .all(|p| p.transform.is_finite() && p.source < v.files.len())
                );
                if player == "pl0102" && frame.shots >= 16 {
                    assert!(v.decorative_from >= frame.shots);
                }
            }
            assert!(particles > 0);
            if player == "pl062a" {
                assert!(jets > 0 && beams > 0);
            } else {
                assert!(peak >= 16);
            }
        }
        Ok(())
    }

    #[test]
    #[cfg(feature = "preview")]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn demo_keeps_its_final_frame_until_the_display_takes_it() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let seed = 67643390;
        let mut scene = game.deploy(game.demonstration(seed)?, seed, true)?;
        crate::game::demonstration::Audience::start(&mut scene, seed, 4, 3)?;
        let mut audio = Audio::new(&game.library, None);
        run(&mut scene, &mut audio, 2, |exchange, _| {
            let (state, _) = exchange
                .changed
                .wait_timeout_while(exchange.state.lock().unwrap(), Duration::from_secs(3), |s| {
                    !s.stop
                })
                .unwrap();
            assert!(state.stop && state.ready);
            drop(state);
            let mut frame = Frame::default();
            exchange.next(UnitCommand::default(), &mut frame)?;
            assert_eq!(frame.timing.ticks, 7);
            Ok(())
        })?;
        assert_eq!(scene.timing.ticks, 7);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn slow_display_pause_switch_and_exit() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = crate::game::Game::load(crate::paths(disc.into(), content), std::path::Path::new(&cache))?;
        let mut selection = game.defaults();
        selection.mission = Some(0);
        selection.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        let mut scene = game.start(selection, 274_238_604)?;
        let mut audio = Audio::new(&game.library, scene.music);
        #[cfg(feature = "preview")]
        let lesson = Audio::lesson_clip(&game.library, 14, 41).context("Mission 1 voice")?;
        run(&mut scene, &mut audio, 3, |exchange, available| {
            assert_eq!(available, 3);
            let mut frame = Frame::default();
            exchange.next(UnitCommand::default(), &mut frame)?;
            let first = frame.timing.ticks;
            std::thread::sleep(Duration::from_millis(150));
            exchange.next(UnitCommand::default(), &mut frame)?;
            assert!(frame.timing.ticks > first + 1);
            assert_eq!(frame.units.len(), 5);
            exchange.pause(true, true);
            #[cfg(feature = "preview")]
            exchange.lesson_voice(lesson);
            // At most the tick already in progress can complete during pause.
            let latest = || {
                let state = exchange.state.lock().unwrap();
                if state.ready {
                    state.frame.timing.ticks
                } else {
                    frame.timing.ticks
                }
            };
            let paused = latest();
            std::thread::sleep(Duration::from_millis(100));
            assert!(latest() <= paused + 1);
            #[cfg(feature = "preview")]
            assert!(exchange.state.lock().unwrap().lesson.is_none());
            exchange.pause(false, false);
            exchange.next(UnitCommand::default(), &mut frame)?;
            let resumed = frame.timing.ticks;
            exchange.next(UnitCommand::default(), &mut frame)?;
            assert!(frame.timing.ticks > resumed);
            exchange.pause(true, false);
            Ok(())
        })
    }

    #[test]
    #[cfg(any(target_os = "vita", feature = "preview"))]
    fn first_packet_discards_released_countdown_taps() {
        use crate::game::Opening;
        let mut input = Input::default();
        input.submit(UnitCommand {
            special: true,
            jump: true,
            ..Default::default()
        });
        input.submit(UnitCommand {
            attack: true,
            jump: true,
            ..Default::default()
        });
        let first = input.sample_opening(Opening::Released);
        assert!(first.attack && first.jump && !first.special);
        assert!(!input.sample_opening(Opening::Playing(0)).special);
    }

    #[test]
    fn keeps_short_taps_and_continuous_holds() {
        let mut input = Input::default();
        input.submit(UnitCommand {
            attack: true,
            ..Default::default()
        });
        input.submit(UnitCommand {
            jump: true,
            ..Default::default()
        });
        let first = input.sample();
        assert!(first.attack && first.jump);
        let next = input.sample();
        assert!(!next.attack && next.jump);
    }
    #[test]
    fn replaces_stale_frames_and_recycles_the_display_buffer() {
        let exchange = Exchange::default();
        let mut back = Frame::default();
        for tick in 1..=10 {
            back.timing.ticks = tick;
            exchange.publish(&mut back);
        }
        let mut front = Frame::default();
        exchange.next(UnitCommand::default(), &mut front).unwrap();
        assert_eq!(front.timing.ticks, 10);
        exchange.stop();
        assert!(exchange.next(UnitCommand::default(), &mut front).is_err());
    }
}
