use crate::diagnostics::{BattleLog, micros};
use crate::game::{Game, Selection, stick};
use crate::pipeline::{Exchange, Frame};
use crate::render::{BLUE, DARK, GOLD, Ui, WHITE, World};
use anyhow::{Context, Result, ensure};
use capsule_content::library::ContentPaths;
use capsule_simulation::{battle::BattleOutcome, input::UnitCommand};
use std::path::Path;
#[cfg(all(feature = "preview", not(target_os = "vita")))]
mod burst_preview;
mod demo;
mod desk;
mod ending;
mod film;
mod lesson;
mod menu;
mod objective;
mod pause;
#[cfg(any(vita_debugger, feature = "preview"))]
mod room_check;
mod versus;
use menu::Menu;

fn capture(_ui: &Ui, _name: &str, _when: bool) -> Result<()> {
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if _when && std::env::var_os("CAPSULE_CAPTURE").is_some() {
        screenshot(_ui, &format!("{_name}.ppm"))?;
    }
    Ok(())
}

unsafe extern "C" {
    fn open_screen() -> i32;
    fn poll_pad(axes: *mut u8) -> u32;
}

const SELECT: u32 = 1;
const START: u32 = 8;
const UP: u32 = 16;
const RIGHT: u32 = 32;
const DOWN: u32 = 64;
const LEFT: u32 = 128;
const L: u32 = 256;
const R: u32 = 512;
const TRIANGLE: u32 = 4096;
const CIRCLE: u32 = 8192;
const CROSS: u32 = 16384;
const SQUARE: u32 = 32768;
const QUIT: u32 = 1 << 31;

#[derive(Default)]
struct Pad {
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    script: Option<std::collections::VecDeque<u32>>,
    held: u32,
    pressed: u32,
    axes: [u8; 2],
    look: [u8; 2],
    raw: u32,
    reserved: u32,
    select_tap: bool,
}

impl Pad {
    fn read(&mut self) {
        self.axes = [128, 128];
        self.look = [128, 128];
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if let Some(script) = &mut self.script {
            let held = script.pop_front().unwrap_or(QUIT);
            self.update(held);
            return;
        }
        let mut sticks = [128; 4];
        let held = unsafe { poll_pad(sticks.as_mut_ptr()) };
        self.axes = [sticks[0], sticks[1]];
        self.look = [sticks[2], sticks[3]];
        self.update(held);
    }

    fn update(&mut self, raw: u32) {
        // A plugin can pass the first sample through, then hide buttons while
        // its menu is open. Ignore the rest of a hotkey until it is released.
        if raw & SELECT != 0 && raw & (UP | DOWN) != 0 {
            self.reserved |= SELECT | UP | DOWN;
        }
        if raw & (L | R) == (L | R) && raw & (SELECT | START) != 0 {
            self.reserved |= L | R | SELECT | START;
        }
        self.reserved &= raw;
        let held = raw & !self.reserved;
        self.pressed = held & !self.raw & !SELECT;
        if raw == 0 && self.select_tap {
            self.pressed |= SELECT;
        }
        if raw != SELECT || self.reserved != 0 {
            self.select_tap = false;
        } else if self.raw & SELECT == 0 {
            self.select_tap = true;
        }
        self.raw = raw;
        self.held = held;
    }
    fn consume_held(&mut self) {
        self.reserved |= self.raw;
        self.pressed = 0;
        self.held = 0;
        self.select_tap = false;
    }
    fn command(&self) -> UnitCommand {
        let held = |button| self.held & button != 0;
        UnitCommand {
            stick: stick(self.axes[0], self.axes[1]),
            attack: held(SQUARE),
            special: held(CIRCLE),
            jump: held(CROSS),
            burst: held(TRIANGLE),
            previous_target: held(L),
            next_target: held(R),
            ally_target: held(UP),
            exchange: held(DOWN),
            next_reserve: held(RIGHT),
            previous_reserve: held(LEFT),
            ..Default::default()
        }
    }
}

fn wrap(current: usize, step: i32, length: usize) -> usize {
    (current as i32 + step).rem_euclid(length as i32) as usize
}

#[derive(Default)]
struct FrameTimes {
    frames: u64,
    previous: crate::diagnostics::Simulation,
    work_start: u64,
    waiting: u64,
    assets: u64,
    drawing: u64,
    present: u64,
    slowest: u64,
    peak_shots: usize,
    peak_pieces: usize,
    effects: u64,
    fx_draws: u64,
    omitted: usize,
    fighters: u64,
    rigid_draws: u64,
    cpu_vertices: u64,
    hud: u64,
}

impl FrameTimes {
    fn graphics(&mut self, scene: &Frame, world: &World) {
        self.hud += world.hud_us;
        self.fighters += world.fighters.us;
        self.rigid_draws += world.fighters.rigid_draws as u64;
        self.cpu_vertices += world.fighters.cpu_vertices as u64;
        self.peak_shots = self.peak_shots.max(scene.shots);
        self.peak_pieces = self.peak_pieces.max(scene.visuals.pieces.len());
        self.effects += world.stats.us;
        self.fx_draws += world.stats.draws as u64;
        self.omitted += world.stats.omitted;
    }

    fn finish(&mut self, start: u64, simulation: u64, loaded: u64, drawn: u64, done: u64) {
        self.frames += 1;
        self.waiting += simulation - start;
        self.assets += loaded - simulation;
        self.drawing += drawn - loaded;
        self.present += done - drawn;
        self.slowest = self.slowest.max(done - start);
    }

    fn reset(scene: &Frame) -> Self {
        Self {
            previous: scene.timing,
            work_start: scene.work_us,
            ..Default::default()
        }
    }
    fn report(&self, log: &BattleLog, scene: &Frame, elapsed: u64) {
        if self.frames == 0 || elapsed == 0 {
            return;
        }
        let n = self.frames;
        let active = scene.units.len();
        let sim = scene.timing.since(self.previous);
        #[cfg(target_os = "vita")]
        let clock = format!(" cpu_mhz={}", crate::diagnostics::clock_mhz());
        #[cfg(not(target_os = "vita"))]
        let clock = "";
        log.record(format_args!(
            "Perf active={active} shots={} fps={} tps={} skipped_frames={} us/frame: wait={} assets={} draw={} present={} worst={} | {} work_us/tick={} stationary_ai={} steering_ai={} frozen={}{clock} peak_shots={} peak_pieces={} fx_us={} fx_draws={} omitted_fx={} fighters_us={} rigid_draws={} cpu_vertices={} hud_us={}",
            scene.shots,
            n * 1_000_000 / elapsed,
            sim.ticks * 1_000_000 / elapsed,
            sim.ticks.saturating_sub(n),
            self.waiting / n,
            self.assets / n,
            self.drawing / n,
            self.present / n,
            self.slowest,
            sim,
            (scene.work_us - self.work_start) / sim.ticks.max(1),
            scene.idle_ai,
            scene.steering_ai,
            u8::from(scene.frozen),
            self.peak_shots,
            self.peak_pieces,
            self.effects / n,
            self.fx_draws / n,
            self.omitted,
            self.fighters / n,
            self.rigid_draws / n,
            self.cpu_vertices / n,
            self.hud / n
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paging_wraps_both_ways_even_for_short_lists() {
        assert_eq!(wrap(0, -1, 225), 224);
        assert_eq!(wrap(2, 10, 3), 0);
        assert_eq!(wrap(0, -10, 3), 2);
    }

    #[test]
    fn plugin_shortcuts_do_not_trigger_menu_or_battle_actions() {
        for chord in [SELECT | UP, SELECT | DOWN, L | R | SELECT, L | R | START] {
            let mut pad = Pad::default();
            for sample in [chord, chord, chord & !(UP | DOWN | L | R), 0] {
                pad.update(sample);
                assert_eq!(pad.pressed, 0);
                assert_eq!(pad.held, 0);
            }
        }
        let mut pad = Pad::default();
        for sample in [SELECT, SELECT | UP, UP, 0, SELECT, SELECT] {
            pad.update(sample);
            assert_eq!(pad.pressed, 0);
        }
        pad.update(0);
        assert_eq!(pad.pressed, SELECT);
        pad.update(0);
        assert_eq!(pad.pressed, 0);
        pad.update(CIRCLE);
        assert_eq!(pad.pressed, CIRCLE);
    }

    #[test]
    fn briefing_skip_is_consumed_until_release() {
        for key in [SELECT, START, CROSS, CIRCLE, SQUARE, TRIANGLE, L, R] {
            let mut pad = Pad::default();
            pad.update(key);
            pad.consume_held();
            for sample in [key, key, 0] {
                pad.update(sample);
                assert_eq!(pad.pressed | pad.held, 0);
            }
            pad.update(key);
            if key == SELECT {
                pad.update(0);
            }
            assert_eq!(pad.pressed, key);
        }
    }

    #[test]
    fn buttons_are_independent_and_stick_is_radial() {
        let pad = Pad {
            held: CROSS | R | SQUARE,
            axes: [255, 0],
            ..Default::default()
        };
        let cmd = pad.command();
        assert!(cmd.jump && cmd.attack && cmd.next_target);
        assert!(!cmd.special && !cmd.previous_target && !cmd.burst);
        assert!(cmd.stick.x > 0. && cmd.stick.y > 0.);
        assert!((cmd.stick.length() - 1.).abs() < 0.0001);
        assert_eq!(stick(133, 119), glam::Vec2::ZERO);
    }
}

// Clear the outgoing scene at the transition boundary. Story illustrations
// belong to the event that requests them, never to an asset load.
fn blackout(ui: &mut Ui) {
    ui.begin();
    ui.overlay([0, 0, 0, 255]);
    ui.finish();
}

fn play(game: &Game, menu: &mut Menu, pad: &mut Pad, ui: &mut Ui) -> Result<bool> {
    let choice = menu.choice;
    if let Some(battle) = &menu.force_battle {
        checkpoint!(
            "Battle requested: Force Battle, GF {:?}, CPU level {}",
            battle.setup.energy,
            battle.setup.skill
        );
    } else if let Some((course, round)) = choice.challenge {
        checkpoint!(
            "Battle requested: Challenge {}:{} player {}",
            game.rounds(course)?,
            round + 1,
            game.roster[choice.player]
        );
    } else {
        checkpoint!(
            "Battle requested: player {}, CPU {}, level {}",
            game.roster[choice.player],
            game.roster[choice.enemy],
            choice.skill
        );
    }
    blackout(ui);
    #[cfg(target_os = "vita")]
    crate::diagnostics::request_clocks();
    let campaign = menu.story.as_mut().and_then(|s| s.take_battle());
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let burst = burst_preview::mode();
    let seed = micros();
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let seed = if std::env::var_os("CAPSULE_CAPTURE").is_some() {
        std::env::var("CAPSULE_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(seed)
    } else {
        seed
    };
    #[cfg(vita_debugger)]
    let seed = if choice.challenge.is_some() && campaign.is_none() && menu.force_battle.is_none() {
        crate::remote::challenge_seed(seed)
    } else {
        seed
    };
    let plan = if let Some(index) = campaign {
        let story = &menu.story.as_ref().unwrap().campaign;
        story.plan(game, &game.missions[index])?
    } else if let Some(battle) = &menu.force_battle {
        let plan = match battle.seats {
            Some(seats) => battle.setup.seated_plan(game, seed, seats)?,
            None => battle.setup.plan(game, seed)?,
        };
        checkpoint!(
            "Force Battle: {} vs {} borgs, stage {}, timer {:?}",
            plan.teams[0].commanders[0].squad.len(),
            plan.teams[1].commanders[0].squad.len(),
            plan.stage,
            plan.ending.time
        );
        plan
    } else if let Some((_, squad)) = &menu.course_force {
        let mut plan = game.setup(choice, seed)?;
        plan.teams[0].commanders[0].squad.clone_from(squad);
        plan
    } else if let Some((stock, selected)) = menu.force() {
        let mut plan = game.setup(choice, seed)?;
        plan.teams[0].commanders[0].squad = stock
            .paid_at(selected, 2000)
            .iter()
            .map(|&i| stock.units[i].member())
            .collect();
        plan
    } else {
        game.setup(choice, seed)?
    };
    let lib = &game.library;
    let mission = choice
        .mission
        .map(|index| &lib.missions[&game.missions[index]].battle);
    let introduce = campaign.is_some() || choice.mission.is_none();
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let introduce = introduce || std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("versus");
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let preview = if let Some(paired) = burst {
        Some(burst_preview::deploy(game, choice, paired)?)
    } else if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("stairs") {
        Some(game.start(choice, 5_826_778)?)
    } else {
        None
    };
    #[cfg(target_os = "vita")]
    let preview: Option<crate::game::Match> = None;
    let force = if campaign.is_some() {
        menu.story
            .as_ref()
            .and_then(|s| s.campaign.builds_force.then_some(s.campaign.name.as_str()))
    } else if let Some(battle) = &menu.force_battle {
        Some(battle.name())
    } else if let Some((name, _)) = &menu.course_force {
        Some(name.as_str())
    } else {
        menu.force().map(|(s, selected)| s.forces[selected].name.as_str())
    };
    let (mut scene, mut world, mut audio) = if introduce && preview.is_none() {
        let Some(loaded) =
            versus::load_battle(game, plan, seed, choice, force, menu.options.levels(), pad, ui)?
        else {
            return Ok(false);
        };
        loaded
    } else {
        let mut scene = match preview {
            Some(scene) => scene,
            None => game.deploy(plan, seed, true)?,
        };
        let music = scene.music;
        let (mut world, audio) = std::thread::scope(|scope| -> Result<_> {
            let load = || {
                let audio = crate::audio::Prepared::battle(lib, music, false);
                if let Some(plan) = mission {
                    audio.mission(lib, plan)
                } else {
                    audio
                }
            };
            let pending = std::thread::Builder::new()
                .stack_size(2 * 1024 * 1024)
                .spawn_scoped(scope, load);
            let mut world = World::new(&mut scene, lib)?;
            if let Some(plan) = mission {
                world.prepare_faces(lib, plan, &scene.battle);
            }
            let audio = match pending {
                Ok(worker) => worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Audio loader failed"))?,
                Err(_) => load(),
            };
            if let (Some(plan), Some(show)) = (mission, audio.burst()) {
                world.prepare_burst(lib, plan, &scene.battle, show);
            }
            Ok((world, audio))
        })?;
        world.prepare_names(&scene, lib, mission, None);
        world.prepare_reserves(&scene, lib, None)?;
        (scene, world, audio.with_cue(menu.options.levels()).start(lib))
    };
    let speakers = mission.map(|_| crate::audio::waves::verdict::Speakers::deployed(lib, &scene.battle));
    let teaching = campaign.filter(|_| !menu.story.as_ref().is_some_and(|s| s.campaign.replaying()));
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let teaching = if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("lesson") {
        Some(0)
    } else {
        teaching
    };
    let tutorial = teaching
        .map(|index| lesson::Lesson::mission(game, index))
        .transpose()?
        .flatten();
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if let Some(paired) = burst {
        return burst_preview::capture(game, &mut scene, audio, &mut world, ui, paired);
    }
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if matches!(
        std::env::var("CAPSULE_CAPTURE").as_deref(),
        Ok("finish" | "loss" | "stairs")
    ) {
        let last = ending::preview(&mut scene)?;
        world.load_visible(&last, lib)?;
        ending::show(game, &mut scene, speakers, &mut world, &mut audio, pad, ui, last)?;
        return Ok(false);
    }
    let objective = mission.and_then(|m| m.objective).and_then(|id| {
        objective::Objective::load(lib, id)
            .map_err(|e| checkpoint!("Objective {id}: {e:#}"))
            .ok()
    });
    // GG4E08 800286FC: arrival cue and a 32-tick fade in from VS.
    audio.sound(0x176);
    scene.begin_opening(objective.is_some());
    // The trace owns the writer until after results, so the last hit
    // doesn't wait for any outstanding card writes.
    #[cfg(vita_debugger)]
    let trace = crate::remote::Trace::start(scene.voice_seed);
    let mut last = Frame::default();
    let (mut audio, keep) = crate::pipeline::play(
        &mut scene,
        audio,
        lib,
        menu.options.workers,
        |exchange, available| {
            menu.options.workers = menu.options.workers.min(available);
            checkpoint!("Simulation threads={}", menu.options.workers);
            display(
                game,
                menu,
                pad,
                ui,
                &mut world,
                exchange,
                available,
                tutorial,
                objective,
                &mut last,
                #[cfg(vita_debugger)]
                &trace,
            )
        },
    )?;
    #[cfg(vita_debugger)]
    trace.flush();
    #[cfg(vita_debugger)]
    audio.report_music();
    if keep && scene.battle.outcome().is_some() {
        menu.won = scene.battle.outcome() == Some(BattleOutcome::Won(0));
        if let Some(index) = campaign {
            menu.story
                .as_mut()
                .unwrap()
                .finish(game, index, &scene, menu.won)?;
        }
        ending::show(game, &mut scene, speakers, &mut world, &mut audio, pad, ui, last)
    } else {
        Ok(keep)
    }
}

fn display(
    game: &Game,
    menu: &mut Menu,
    pad: &mut Pad,
    ui: &mut Ui,
    world: &mut World,
    exchange: &Exchange,
    available: usize,
    mut tutorial: Option<lesson::Lesson>,
    mut objective: Option<objective::Objective>,
    last: &mut Frame,
    #[cfg(vita_debugger)] trace: &crate::remote::Trace,
) -> Result<bool> {
    checkpoint!("Entering independent display loop");
    let log = BattleLog::start();
    let mut scene = Frame::default();
    let mut log_start = micros();
    let mut times = FrameTimes::default();
    let mut sample_start = log_start;
    let mut frames = 0u64;
    let mut ticks = 0u64;
    let mut first_frame = true;
    let mut first_playable = true;
    let mut overlay = false;
    let mut stats = String::new();
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let mut frame = 0;
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let mut faces = std::collections::BTreeSet::new();
    loop {
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("pause") && matches!(frame, 45 | 75) {
            let mut keys = std::collections::VecDeque::from(vec![0; 190]);
            keys[0] = START;
            keys[43] = DOWN;
            if frame == 45 {
                keys[47] = TRIANGLE;
                keys[55] = START;
            } else {
                keys[50] = CROSS;
            }
            pad.script = Some(keys);
        }
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if !first_frame && scene.opening.playing() && pad.pressed & START != 0 {
            let changed = micros();
            exchange.pause(true, menu.options.workers > 1);
            #[cfg(vita_debugger)]
            trace.flush();
            times.report(&log, &scene, changed.saturating_sub(log_start));
            checkpoint!("Pause: true");
            match pause::show(
                &scene,
                world,
                ui,
                pad,
                exchange,
                &mut menu.options.workers,
                available,
            )? {
                pause::Answer::Quit => return Ok(false),
                pause::Answer::GiveUp => {
                    checkpoint!("Leaving battle");
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("pause") {
                        ensure!(frame == 75, "Did not resume after the first pause");
                        return Ok(false);
                    }
                    return Ok(true);
                }
                pause::Answer::Resume => (),
            }
            #[cfg(target_os = "vita")]
            crate::diagnostics::request_clocks();
            exchange.pause(false, menu.options.workers > 1);
            checkpoint!("Pause: false");
            frames = 0;
            ticks = scene.timing.ticks;
            sample_start = micros();
            times = FrameTimes::reset(&scene);
            log_start = sample_start;
        }
        let now = micros();
        {
            if pad.pressed & SELECT != 0 {
                overlay = !overlay;
                log.record(format_args!("Performance overlay: {overlay}"));
            }
            #[cfg(vita_debugger)]
            trace.step(1, scene.units.len());
            #[cfg(vita_debugger)]
            let previous = scene.timing;
            exchange.next(pad.command(), &mut scene)?;
            let after_sim = micros();
            #[cfg(vita_debugger)]
            {
                trace.step(2, scene.units.len());
                trace.sample(&scene, previous);
            }
            world.load_visible(&scene, &game.library)?;
            if scene.outcome.is_none() && tutorial.as_ref().is_some_and(|l| scene.timing.ticks >= l.wait) {
                let mut lesson = tutorial.take().unwrap();
                exchange.pause(true, menu.options.workers > 1);
                #[cfg(vita_debugger)]
                trace.flush();
                checkpoint!("Teaching at tick {}", scene.timing.ticks);
                times.report(&log, &scene, micros().saturating_sub(log_start));
                if !lesson.show(
                    pad,
                    ui,
                    |_| world.draw(&scene),
                    |clip| exchange.lesson_voice(clip),
                )? {
                    return Ok(false);
                }
                exchange.pause(false, menu.options.workers > 1);
                log_start = micros();
                sample_start = log_start;
                frames = 0;
                ticks = scene.timing.ticks;
                times = FrameTimes::reset(&scene);
                continue;
            }
            let after_load = micros();
            #[cfg(vita_debugger)]
            trace.step(3, 0);
            ui.begin();
            world.draw(&scene);
            match scene.opening {
                crate::game::Opening::Objective(tick) => {
                    if let Some(goal) = &objective {
                        goal.draw(tick);
                    }
                }
                crate::game::Opening::Ready(_) => objective = None,
                _ => {}
            }
            if scene.timing.ticks < 32 {
                ui.overlay([0, 0, 0, ((32 - scene.timing.ticks) * 255 / 32) as u8]);
            }
            times.graphics(&scene, world);
            let stats_fx = world.stats;
            #[cfg(vita_debugger)]
            trace.graphics(&scene, &world, menu.options.workers);
            #[cfg(vita_debugger)]
            if scene.arrivals != 0 || world.scene_loads() != 0 {
                log.record(format_args!(
                    "Wave tick={} arrivals={} loads={} wait_us={} asset_us={} hud_us={} | {}",
                    scene.timing.ticks,
                    scene.arrivals,
                    world.scene_loads(),
                    after_sim - now,
                    after_load - after_sim,
                    world.hud_us,
                    scene.timing.since(previous)
                ));
            }
            let elapsed = now.saturating_sub(sample_start);
            if overlay && elapsed >= 1_000_000 {
                stats = format!(
                    "{} FPS    {} ticks/s",
                    frames * 1_000_000 / elapsed,
                    (scene.timing.ticks - ticks) * 1_000_000 / elapsed
                );
                #[cfg(target_os = "vita")]
                stats.push_str(&format!(
                    "    {} MHz    {} MiB free",
                    crate::diagnostics::clock_mhz(),
                    crate::diagnostics::heap_mb()
                ));
                frames = 0;
                ticks = scene.timing.ticks;
                sample_start = now;
            }
            if overlay {
                ui.rect([310., 3., 345., 26.], DARK);
                ui.text(316., 5., 20., &stats, GOLD);
            }
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                if scene.opening.playing() {
                    frame += 1;
                }
                if matches!(
                    std::env::var("CAPSULE_CAPTURE").as_deref(),
                    Ok("ready" | "challenge")
                ) {
                    use crate::game::Opening;
                    match scene.opening {
                        Opening::Objective(t @ (15 | 50 | 104)) => screenshot(ui, &format!("goal-{t}.ppm"))?,
                        Opening::Ready(t @ (5 | 45 | 89)) => screenshot(ui, &format!("ready-{t}.ppm"))?,
                        Opening::Playing(_) if matches!(frame, 15 | 35) => {
                            screenshot(ui, &format!("fight-{frame}.ppm"))?
                        }
                        _ => {}
                    }
                }
                if matches!(
                    std::env::var("CAPSULE_CAPTURE").as_deref(),
                    Ok("wave" | "chatter")
                ) {
                    for face in scene.faces.iter().flatten() {
                        if face.height == 4 && faces.insert((face.speaker, face.picture)) {
                            screenshot(ui, &format!("wave-{}-{}.ppm", face.speaker, face.picture))?;
                            checkpoint!(
                                "Wave face: {}:{} at {}",
                                face.speaker,
                                face.picture,
                                scene.timing.ticks
                            );
                        }
                    }
                    let limit = if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("chatter") {
                        1200
                    } else {
                        750
                    };
                    if scene.timing.ticks >= limit || scene.outcome.is_some() {
                        ensure!(!faces.is_empty(), "No wave faces");
                        return Ok(false);
                    }
                } else if frame == 150 {
                    screenshot(ui, "battle.ppm")?;
                    return Ok(false);
                }
            }
            ui.flush();
            let after_draw = micros();
            #[cfg(vita_debugger)]
            trace.step(4, 0);
            unsafe { crate::render::present() }
            let done = micros();
            #[cfg(vita_debugger)]
            {
                trace.step(0, 0);
                trace.long_frame(
                    &scene,
                    previous,
                    [now, after_sim, after_load, after_draw, done],
                    stats_fx.us,
                );
            }
            if done - now >= 100_000 {
                let wait = after_sim - now;
                let assets = after_load - after_sim;
                let draw = after_draw - after_load;
                let present = done - after_draw;
                let loads = world.scene_loads();
                log.record(format_args!(
                    "Slow frame tick={} shots={} loads={loads} us: wait={wait} assets={assets} draw={draw} fx={} present={present}",
                    scene.timing.ticks, scene.shots, stats_fx.us
                ));
                #[cfg(vita_debugger)]
                trace.slow_frame([
                    done,
                    scene.timing.ticks,
                    scene.shots as u64,
                    loads as u64,
                    wait,
                    assets,
                    draw,
                    stats_fx.us,
                    present,
                ]);
            }
            times.finish(now, after_sim, after_load, after_draw, done);
            if done - log_start >= 3_000_000 || scene.outcome.is_some() {
                times.report(&log, &scene, done - log_start);
                log_start = done;
                times = FrameTimes::reset(&scene);
            }
            if scene.outcome.is_some() {
                *last = scene;
                return Ok(true);
            }
            if first_frame {
                log.record(format_args!("First battle frame presented"));
                first_frame = false;
            }
            if first_playable && scene.opening.playing() {
                log.record(format_args!(
                    "Fight: first playable frame at tick {}",
                    scene.timing.ticks
                ));
                first_playable = false;
            }
            frames += 1;
        }
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn reserve_preview(game: &Game, ui: &mut Ui) -> Result<()> {
    let mut choice = game.defaults();
    let third = game
        .roster
        .iter()
        .position(|id| id.as_str() == "pl0600")
        .context("Reserve")?;
    choice.reserves = [Some(choice.enemy), Some(third)];
    let mut plan = game.setup(choice, 42)?;
    plan.teams[1].commanders[0].is_player = true;
    plan.teams[1].commanders[0].commander = Some("commander_01".parse()?);
    let mut scene = game.deploy(plan, 42, true)?;
    let mut world = World::new(&mut scene, &game.library)?;
    let name = world.prepare_names(&scene, &game.library, None, Some("Squad"));
    ensure!(name.is_some(), "Missing squad name");
    let intro = versus::Intro::load(game, &scene, choice, name)?;
    world.prepare_reserves(&scene, &game.library, Some(intro.into_icons()))?;
    let mut frame = Frame::default();
    let mut history = Default::default();
    let id = scene.player().context("Player")?;
    let mut exchanged = false;
    for tick in 1..=480 {
        scene.tick(UnitCommand {
            next_reserve: matches!(tick, 151 | 155),
            previous_reserve: tick == 153,
            exchange: tick >= 157 && !exchanged,
            ..Default::default()
        })?;
        frame.capture(&scene, &mut history);
        let player = scene.battle.unit(id).context("Unit")?;
        let arrived = player.profile().id == game.roster[third];
        if matches!(tick, 120 | 140 | 150..=156 | 215 | 230 | 245 | 260 | 290 | 340) || arrived && !exchanged
        {
            checkpoint!(
                "Exchange {tick}: {} hidden={} position={:?} eye={:?} lock={:?}",
                player.state().body.role,
                player.state().body.is_hidden,
                player.target_point(),
                frame.eye,
                scene.battle.place_aimed_at(id)
            );
            let reserve = frame.panel.reserve.context("No chosen reserve")?;
            let next = scene
                .battle
                .waiting(id)
                .nth(scene.battle.chosen(id).context("No next")?)
                .context("No waiting member")?;
            let expected = if arrived {
                choice.player
            } else if matches!(tick, 151 | 152 | 155..) {
                third
            } else {
                choice.enemy
            };
            ensure!(
                next.profile.id == game.roster[expected],
                "Unexpected reserve at {tick}"
            );
            ensure!(
                next.profile.borg.icon.as_ref().map(|icon| icon.piece) == reserve.icon,
                "Wrong miniature"
            );
            world.load_visible(&frame, &game.library)?;
            ui.begin();
            world.draw(&frame);
            screenshot(ui, &format!("reserve-{tick}.ppm"))?;
            ui.finish();
            checkpoint!(
                "Reserve {tick}: {} icon={:?} arrows={} exchanged={arrived}",
                next.profile.id,
                reserve.icon,
                reserve.arrows
            );
        }
        exchanged |= arrived;
    }
    ensure!(exchanged, "Borg exchange did not complete");
    Ok(())
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn chrono_preview(game: &Game, ui: &mut Ui) -> Result<()> {
    let mut choice = game.defaults();
    choice.player = game
        .roster
        .iter()
        .position(|p| p.as_str() == "pl0707")
        .context("Chrono Samurai")?;
    let borg = game.index.borg(&game.roster[choice.player])?;
    let charge = borg.weapons["special"].charge.context("Time stop charge")? as usize;
    // Use a second idle controller so a CPU hit cannot cancel the charge.
    let mut plan = game.setup(choice, 42)?;
    plan.teams[1].commanders[0].is_player = true;
    let mut scene = game.deploy(plan, 42, true)?;
    let mut world = World::new(&mut scene, &game.library)?;
    let mut frame = Frame::default();
    let mut history = Default::default();
    let mut stopped = 0;
    for tick in 0..charge + 1000 {
        scene.tick(UnitCommand {
            special: (120..charge + 160).contains(&tick),
            ..Default::default()
        })?;
        frame.capture(&scene, &mut history);
        ensure!(
            frame.negative == scene.battle.time_is_stopped(),
            "Time stop signal"
        );
        if frame.negative {
            stopped += 1;
            if stopped != 36 {
                continue;
            }
            world.load_visible(&frame, &game.library)?;
            for hud in [false, true] {
                for negative in [false, true] {
                    frame.negative = negative;
                    ui.begin();
                    world.draw_view(&frame, hud);
                    screenshot(ui, &format!("chrono-{hud}-{negative}.ppm"))?;
                    ui.finish();
                }
            }
        } else if stopped > 0 {
            ensure!(stopped >= 36, "Short time stop");
            world.load_visible(&frame, &game.library)?;
            ui.begin();
            world.draw(&frame);
            screenshot(ui, "chrono-resumed.ppm")?;
            ui.finish();
            checkpoint!("Chrono Samurai: {stopped} negative ticks, resumed at {tick}");
            return Ok(());
        }
    }
    anyhow::bail!("No completed time stop")
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub struct BarragePreview {
    world: World,
    ui: Ui,
    frame: Frame,
    history: crate::visuals::History,
    peaks: [usize; 4],
    every_tick: bool,
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
impl BarragePreview {
    pub fn new(game: &Game, scene: &mut crate::game::Match) -> Result<Self> {
        ensure!(unsafe { open_screen() } != 0, "Could not open display");
        let mut world = World::new(scene, &game.library)?;
        world.prepare_names(scene, &game.library, None, None);
        world.prepare_reserves(scene, &game.library, None)?;
        Ok(Self {
            world,
            ui: Ui::new(),
            frame: Frame::default(),
            history: Default::default(),
            peaks: [0; 4],
            every_tick: std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("all"),
        })
    }
    pub fn sample(&mut self, game: &Game, scene: &crate::game::Match) -> Result<()> {
        self.frame.capture(scene, &mut self.history);
        let v = &self.frame.visuals;
        let counts = [
            self.frame.shots,
            v.jets,
            v.beams,
            v.pieces.len() - v.decorative_from,
        ];
        let ticks = scene.timing.ticks;
        let peaks = std::array::from_fn::<_, 4, _>(|i| counts[i] > self.peaks[i]);
        if !self.every_tick && self.frame.arrivals == 0 && ticks % 30 != 0 && !peaks.contains(&true) {
            return Ok(());
        }
        let start = micros();
        self.world.load_visible(&self.frame, &game.library)?;
        let assets = micros() - start;
        self.ui.begin();
        self.world.draw(&self.frame);
        let stats = self.world.stats;
        println!(
            "tick={ticks} shots={} jets={} beams={} decorative={} vertices={} draws={} omitted={} loads={} fighters_us={} rigid_draws={} cpu_vertices={} hud_us={} arrivals={} asset_us={assets} fx_us={}",
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            stats.vertices,
            stats.draws,
            stats.omitted,
            self.world.scene_loads(),
            self.world.fighters.us,
            self.world.fighters.rigid_draws,
            self.world.fighters.cpu_vertices,
            self.world.hud_us,
            self.frame.arrivals,
            stats.us
        );
        self.ui.flush();
        for (i, name) in ["shots", "jets", "beams", "particles"].iter().enumerate() {
            if peaks[i] {
                self.peaks[i] = counts[i];
                capture_pixels(&format!("barrage-{name}.ppm"))?;
            }
        }
        unsafe { crate::render::present() }
        Ok(())
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn screenshot(ui: &Ui, name: &str) -> Result<()> {
    ui.flush();
    capture_pixels(name)
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn capture_pixels(name: &str) -> Result<()> {
    use std::io::Write;
    unsafe extern "C" {
        fn capture(pixels: *mut u8);
    }
    let mut pixels = vec![0u8; 960 * 544 * 3];
    unsafe { capture(pixels.as_mut_ptr()) }
    let mut out = std::fs::File::create(name)?;
    out.write_all(b"P6\n960 544\n255\n")?;
    for row in pixels.chunks_exact(960 * 3).rev() {
        out.write_all(row)?;
    }
    Ok(())
}

fn report(error: &anyhow::Error, pad: &mut Pad, ui: &mut Ui) {
    let detail = format!("{error:#}");
    checkpoint!("Error: {detail}");
    #[cfg(target_os = "vita")]
    let _ = std::fs::write("ux0:data/capsule/error.txt", &detail);
    eprintln!("{detail}");
    loop {
        ui.message("Error    /    Cross to close", &detail);
        pad.read();
        if pad.pressed & (CROSS | QUIT) != 0 {
            return;
        }
    }
}

#[cfg(vita_debugger)]
fn choose_remote(remote: &mut crate::remote::Remote, ui: &mut Ui, pad: &mut Pad) -> Result<()> {
    let peer = crate::remote::Remote::peer()?;
    loop {
        ui.begin();
        ui.text(54., 45., 52., "VitaDebugger", BLUE);
        ui.text(
            54.,
            129.,
            32.,
            &format!("PC: {peer}     /     Trusted private Wi-Fi only"),
            WHITE,
        );
        ui.text(
            54.,
            178.,
            26.,
            "No authentication or encryption. Quit the app to disconnect.",
            GOLD,
        );
        ui.text(54., 248., 30., "Cross   Send live performance logs only", WHITE);
        ui.text(
            54.,
            298.,
            30.,
            "Triangle   Start GDB  /  Requires KuBridge loaded",
            WHITE,
        );
        ui.text(54., 382., 26., "Circle   Cancel", BLUE);
        ui.finish();
        pad.read();
        if pad.pressed & CIRCLE != 0 {
            return Ok(());
        }
        if pad.pressed & (CROSS | TRIANGLE) != 0 {
            ui.message("VitaDebugger", "Starting Wi-Fi session...");
            return remote.start(peer, pad.pressed & TRIANGLE != 0, true);
        }
    }
}

const LOGO_TICKS: u32 = 240;

fn logo_fade(tick: u32) -> u8 {
    let share = tick.min(LOGO_TICKS.saturating_sub(tick)).min(60);
    255 - (255 * share / 60) as u8
}

pub fn run(paths: ContentPaths, cache: &Path) -> Result<()> {
    ensure!(unsafe { open_screen() } != 0, "Could not open display");
    checkpoint!("Creating UI and uploading font");
    let mut ui = Ui::new();
    let mut pad = Pad::default();
    ui.begin();
    ui.overlay([0, 0, 0, 255]);
    ui.finish();
    checkpoint!("Loading screen presented");
    let start = micros();
    ui.warm_up_effects();
    checkpoint!("Prepared effect shaders in {} us", micros() - start);
    let result = (|| {
        ensure!(
            paths.disc.is_file(),
            "Copy game.iso or game.rvz into ux0:data/capsule/"
        );
        ensure!(
            cache.is_file(),
            "Missing battle.cvdata. Run the PC preparation tool first."
        );
        let (library, index) = crate::cache::load(paths, cache)?;
        let logos = crate::render::screen::logos(&library)?;
        let mut credit = crate::render::screen::vitagl_logo()?;
        let mut skip = false;
        // The two independent jobs overlap the splash. No GL handles are
        // created until both have handed their data to the display thread.
        let (rules, prepared) = std::thread::scope(|scope| -> Result<_> {
            let rules = std::thread::Builder::new()
                .stack_size(4 * 1024 * 1024)
                .spawn_scoped(scope, || Game::compile(&library))?;
            let assets = std::thread::Builder::new()
                .stack_size(4 * 1024 * 1024)
                .spawn_scoped(scope, || menu::prepare(&library))?;
            let mut tick = 0u32;
            while tick < LOGO_TICKS * 2 {
                pad.read();
                skip |= pad.pressed & (START | CROSS | CIRCLE | QUIT) != 0;
                let ready = rules.is_finished() && assets.is_finished();
                if skip && ready {
                    break;
                }
                ui.begin();
                let age = tick % LOGO_TICKS;
                if tick < LOGO_TICKS {
                    ui.overlay([0, 0, 0, 255]);
                    logos();
                } else {
                    ui.overlay([255; 4]);
                    credit(255);
                }
                ui.overlay([0, 0, 0, logo_fade(age)]);
                capture(&ui, "logos", tick == 120)?;
                capture(&ui, "intro-vitagl", tick == LOGO_TICKS + 120)?;
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if std::env::var_os("CAPSULE_COMPARE").is_some()
                    && matches!(age, 0 | 30 | 60 | 180 | 210 | 239)
                {
                    screenshot(&ui, &format!("logo-{}-{age}.ppm", tick / LOGO_TICKS))?;
                }
                ui.finish();
                tick += 1;
            }
            Ok((
                rules
                    .join()
                    .map_err(|_| anyhow::anyhow!("Battle loader failed"))??,
                assets
                    .join()
                    .map_err(|_| anyhow::anyhow!("Desk loader failed"))??,
            ))
        })?;
        Ok((Game::assemble(library, index, rules)?, !skip, Some(prepared)))
    })();
    let (game, mut opening, mut prepared) = match result {
        Ok(pair) => pair,
        Err(error) => {
            report(&error, &mut pad, &mut ui);
            return Err(error);
        }
    };
    #[cfg(any(vita_debugger, feature = "preview"))]
    let mut game = game;
    let mut menu = Menu::new(&game);
    #[cfg(vita_debugger)]
    if pad.held & SQUARE == 0 {
        menu.remote.automatic();
    }
    loop {
        // Leaving choose releases the room, figures and menu mixer before
        // the battle allocates its stage and takes the audio port.
        match menu.choose(&game, &mut pad, &mut ui, opening, prepared.take()) {
            Ok(true) => {}
            Ok(false) => break,
            Err(error) => {
                report(&error, &mut pad, &mut ui);
                return Err(error);
            }
        }
        opening = false;
        #[cfg(any(vita_debugger, feature = "preview"))]
        if let Some(mode) = menu.room_check.take() {
            let result = room_check::run(&mut game, &mut ui, &mut pad, menu.options.levels(), mode);
            crate::room::release(&mut game);
            match result {
                Ok(true) => (),
                Ok(false) => break,
                Err(e) => {
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                        return Err(e);
                    }
                    report(&e, &mut pad, &mut ui);
                }
            }
            continue;
        }
        if menu.demo == Some(demo::Mode::Requested) {
            menu.demo = Some(match demo::run(&game, &menu, &mut pad, &mut ui) {
                Ok(demo::Mode::Quit) => break,
                Ok(next) => next,
                Err(error) => {
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if demo::capturing() {
                        return Err(error);
                    }
                    // An unattended demo should never strand a player in
                    // an error dialog, including after a low-memory load.
                    checkpoint!("Demo unavailable: {error:#}");
                    demo::Mode::Opening
                }
            });
            continue;
        }
        loop {
            menu.won = false;
            match play(&game, &mut menu, &mut pad, &mut ui) {
                Ok(false) => return Ok(()),
                Err(error) => {
                    #[cfg(all(feature = "preview", not(target_os = "vita")))]
                    if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                        return Err(error);
                    }
                    report(&error, &mut pad, &mut ui);
                    break;
                }
                Ok(true) => {}
            }
            if !menu.won {
                break;
            }
            let Some((course, round)) = menu.choice.challenge else {
                break;
            };
            if round + 1 >= game.rounds(course)? {
                menu.cleared = true;
                break;
            }
            menu.choice.challenge = Some((course, round + 1));
        }
    }
    Ok(())
}
