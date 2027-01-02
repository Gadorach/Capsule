//! An unattended battle owns the stage and audio port only after the
//! title room has been released. It never enters the player's results path.
use super::*;
use crate::{audio::Prepared, game::demonstration::Audience, render::screen};
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[derive(Debug, PartialEq, Clone, Copy)]
pub(super) enum Mode {
    Requested,
    Title,
    Opening,
    Quit,
}

#[derive(Deserialize)]
struct Layout {
    appear: u32,
    length: u32,
    fade: u32,
    sounds: Sounds,
    logo: Logo,
}
#[derive(Deserialize)]
struct Sounds {
    start: i64,
}
#[derive(Deserialize)]
struct Logo {
    place: [f32; 3],
    size: [f32; 2],
    area: [f32; 4],
    picture: Picture,
}
#[derive(Deserialize)]
struct Picture {
    scene: Source,
}
#[derive(Deserialize)]
struct Source {
    file: String,
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn capturing() -> bool {
    matches!(
        std::env::var("CAPSULE_CAPTURE").as_deref(),
        Ok("demo" | "demo_skip" | "demo_intro" | "demo_load")
    )
}

pub(super) fn run(game: &Game, menu: &Menu, pad: &mut Pad, ui: &mut Ui) -> Result<Mode> {
    let data: toml::Table = toml::from_str(include_str!(
        "../../../../content/definitions/screens/demonstration.toml"
    ))?;
    let layout: Layout = data["values"].clone().try_into()?;
    let lib = &game.library;
    let seed = micros();
    #[cfg(vita_debugger)]
    let seed = crate::remote::demo_seed(seed);
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let seed = if capturing() {
        std::env::var("CAPSULE_SEED")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(42)
    } else {
        seed
    };
    let plan = game.demonstration(seed)?;
    let logo = &layout.logo;
    let draw_logo = screen::demo_logo(lib, &logo.picture.scene.file, logo.area, logo.place, logo.size)?;
    let music = plan.music;
    checkpoint!(
        "Demo: loading {} with seed {seed}, obstacles {:?}",
        plan.stage,
        plan.obstacles
    );
    // Recheck on the display thread before starting the demo loader.
    #[cfg(target_os = "vita")]
    crate::diagnostics::request_clocks();
    let total = plan.borgs().count().max(1);
    let progress = AtomicUsize::new(0);
    let mut interrupted = None;
    let cancelled = AtomicBool::new(false);
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("demo_load") {
        pad.script = Some([0, START].into());
    }
    let mut loading = || {
        pad.read();
        if pad.pressed & (QUIT | START) != 0 {
            interrupted = Some(if pad.pressed & QUIT != 0 {
                Mode::Quit
            } else {
                Mode::Title
            });
            cancelled.store(true, Ordering::Relaxed);
            return false;
        }
        ui.begin();
        ui.overlay([0, 0, 0, 255]);
        draw_logo();
        let prepared = progress.load(Ordering::Relaxed).min(total);
        ui.rect([686., 503., 228., 4.], [55, 58, 68, 255]);
        ui.rect([686., 503., 228. * prepared as f32 / total as f32, 4.], GOLD);
        ui.text(685., 469., 22., "Start    Return to title", WHITE);
        let phase = (ui.frames % 90) as f32 / 89.;
        ui.rect([686. + 208. * phase, 503., 20., 4.], WHITE);
        ui.finish();
        true
    };
    let loaded = std::thread::scope(|scope| -> Result<_> {
        let stop = &cancelled;
        let done = &progress;
        let worker = std::thread::Builder::new()
            .stack_size(4 * 1024 * 1024)
            .spawn_scoped(scope, move || {
                game.deploy_while(plan, seed, true, Some(done), || !stop.load(Ordering::Relaxed))
            })?;
        while !worker.is_finished() {
            if !loading() {
                break;
            }
        }
        let mut scene = worker
            .join()
            .map_err(|_| anyhow::anyhow!("Demo loader failed"))??;
        ensure!(!cancelled.load(Ordering::Relaxed), "Demo cancelled");
        progress.store(total, Ordering::Relaxed);
        // Upload first. Holding the stage and fighter bitmaps at the same
        // time as both soundtracks pushed real draws under the 32 MiB guard.
        checkpoint!("Demo: preparing graphics");
        crate::game::check_memory().context("Before demo graphics")?;
        let mut world = World::spectator(&mut scene, lib).context("Demo graphics")?;
        world.preload_squads(&mut scene, lib, true, &mut loading)?;
        ensure!(!cancelled.load(Ordering::Relaxed), "Demo cancelled");
        checkpoint!("Demo: preparing sound after upload");
        crate::game::check_memory().context("Before demo sound")?;
        let audio = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn_scoped(scope, move || Prepared::battle(lib, music, true))?;
        while !audio.is_finished() {
            if !loading() {
                break;
            }
        }
        let audio = audio
            .join()
            .map_err(|_| anyhow::anyhow!("Demo audio loader failed"))?;
        Ok((scene, world, audio))
    });
    if let Some(mode) = interrupted {
        checkpoint!("Demo interrupted while loading");
        return Ok(mode);
    }
    let (mut scene, mut world, audio) = loaded.context("Demo preparation")?;
    let mut audio = audio.with_cue(menu.options.levels()).start(lib);
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("demo_intro") {
        pad.script = Some([0; 45].into_iter().chain([START]).collect());
    }
    let opening = {
        crate::game::check_memory().context("Before demo VS")?;
        checkpoint!("Demo: preparing VS");
        let mut intro = versus::Intro::load(game, &scene, game.defaults(), None).context("Demo VS")?;
        match intro.show(&world, pad, ui, &mut audio, true)? {
            versus::Next::Title => {
                checkpoint!("Demo: Start during VS");
                return Ok(Mode::Title);
            }
            versus::Next::Quit => return Ok(Mode::Quit),
            versus::Next::Battle(ticks) => ticks,
        }
    };
    let fade_at = u64::from(layout.length.saturating_sub(opening));
    Audience::start(&mut scene, seed, fade_at, layout.fade)?;
    audio.sound(layout.sounds.start);
    if let Some(n) = music {
        audio.music(lib, n, 1.);
    }
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("demo_skip") {
        pad.script = Some([0; 115].into_iter().chain([START]).collect());
    }
    // Keep the trace alive until the simulation producer has joined.
    #[cfg(vita_debugger)]
    let trace = crate::remote::Trace::demo(seed);
    let (_audio, result) = crate::pipeline::play(
        &mut scene,
        audio,
        lib,
        menu.options.workers,
        |exchange, available| {
            let mut frame = Frame::default();
            let workers = menu.options.workers.min(available);
            checkpoint!("Demo: battle seed={seed} workers={workers}");
            let log = BattleLog::start();
            let mut times = FrameTimes::default();
            let mut culled = 0usize;
            let mut start = micros();
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            let mut shots = [40, 100, 350, 725, 1400, 2150, 3000, 3450].into_iter().peekable();
            loop {
                pad.read();
                if pad.pressed & QUIT != 0 {
                    return Ok(Mode::Quit);
                }
                if pad.pressed & START != 0 {
                    times.report(&log, &frame, micros() - start);
                    return Ok(Mode::Title);
                }
                let now = micros();
                #[cfg(vita_debugger)]
                let previous = frame.timing;
                #[cfg(vita_debugger)]
                trace.step(1, frame.units.len());
                exchange.next(UnitCommand::default(), &mut frame)?;
                let simulated = micros();
                #[cfg(vita_debugger)]
                {
                    trace.step(2, frame.units.len());
                    trace.sample(&frame, previous);
                }
                let tick = frame.timing.ticks;
                world.load_visible(&frame, lib)?;
                let loaded = micros();
                #[cfg(vita_debugger)]
                trace.step(3, 0);
                ui.begin();
                world.draw_view(&frame, false);
                culled += world.fighters.culled;
                times.graphics(&frame, &world);
                #[cfg(vita_debugger)]
                trace.graphics(&frame, &world, workers);
                draw_logo();
                let appear = u64::from(layout.appear);
                let fade = u64::from(layout.fade);
                let dark = if tick < appear {
                    (appear - tick) * 255 / appear
                } else {
                    tick.saturating_sub(fade_at).min(fade) * 255 / fade
                };
                if dark > 0 {
                    ui.overlay([0, 0, 0, dark as u8]);
                }
                #[cfg(all(feature = "preview", not(target_os = "vita")))]
                if capturing()
                    && let Some(n) = shots.next_if(|&n| n <= tick)
                {
                    checkpoint!("Demo: capture {n} at tick {tick}");
                    screenshot(ui, &format!("demo-{n}.ppm"))?;
                }
                ui.flush();
                let drawn = micros();
                #[cfg(vita_debugger)]
                trace.step(4, 0);
                unsafe { crate::render::present() }
                let done = micros();
                #[cfg(vita_debugger)]
                {
                    trace.step(0, 0);
                    trace.long_frame(
                        &frame,
                        previous,
                        [now, simulated, loaded, drawn, done],
                        world.stats.us,
                    );
                }
                times.finish(now, simulated, loaded, drawn, done);
                if world.scene_loads() != 0 || done - now >= 100_000 {
                    log.record(format_args!(
                        "Demo: tick={tick} loads={} us: wait={} assets={} draw={} present={}",
                        world.scene_loads(),
                        simulated - now,
                        loaded - simulated,
                        drawn - loaded,
                        done - drawn
                    ));
                    #[cfg(vita_debugger)]
                    trace.slow_frame([
                        done,
                        tick,
                        frame.shots as u64,
                        world.scene_loads() as u64,
                        simulated - now,
                        loaded - simulated,
                        drawn - loaded,
                        world.stats.us,
                        done - drawn,
                    ]);
                }
                let finished = tick >= fade_at + fade || frame.outcome.is_some();
                if done - start >= 3_000_000 || finished {
                    log.record(format_args!(
                        "Demo: tick={tick} frames={} offscreen_fighters={culled}",
                        times.frames
                    ));
                    culled = 0;
                    times.report(&log, &frame, done - start);
                    times = FrameTimes::reset(&frame);
                    start = done;
                }
                if finished {
                    return Ok(Mode::Opening);
                }
            }
        },
    )?;
    checkpoint!(
        "Demo: {opening} opening ticks, {} battle ticks, exit={result:?}",
        scene.timing.ticks
    );
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    if capturing() && result == Mode::Opening {
        ensure!(
            scene.timing.ticks >= fade_at + u64::from(layout.fade),
            "Early demo exit"
        );
    }
    Ok(result)
}
