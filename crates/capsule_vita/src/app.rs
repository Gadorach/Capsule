use crate::game::{Game, Selection, stick};
use crate::render::{BLUE, DARK, GOLD, Ui, WHITE, World};
use anyhow::{Context, Result, ensure};
use capsule_content::library::ContentPaths;
use capsule_simulation::{battle::BattleOutcome, input::UnitCommand};
use std::path::Path;

unsafe extern "C" {
    fn open_screen() -> i32;
    fn clock_us() -> u64;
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
    held: u32,
    pressed: u32,
    axes: [u8; 2],
}

impl Pad {
    fn read(&mut self) {
        self.axes = [128, 128];
        let held = unsafe { poll_pad(self.axes.as_mut_ptr()) };
        self.pressed = held & !self.held;
        self.held = held;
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
    fn buttons_are_independent_and_stick_is_radial() {
        let pad = Pad {
            held: CROSS | R | SQUARE,
            pressed: 0,
            axes: [255, 0],
        };
        let cmd = pad.command();
        assert!(cmd.jump && cmd.attack && cmd.next_target);
        assert!(!cmd.special && !cmd.previous_target && !cmd.burst);
        assert!(cmd.stick.x > 0. && cmd.stick.y > 0.);
        assert!((cmd.stick.length() - 1.).abs() < 0.0001);
        assert_eq!(stick(133, 119), glam::Vec2::ZERO);
    }
}

struct Menu {
    choice: Selection,
    row: usize,
}

impl Menu {
    fn change(&mut self, game: &Game, buttons: u32) {
        let c = &mut self.choice;
        let rows = if c.mission.is_some() { 3 } else { 5 };
        let vertical = i32::from(buttons & DOWN != 0) - i32::from(buttons & UP != 0);
        self.row = wrap(self.row, vertical, rows);
        let step = i32::from(buttons & RIGHT != 0) - i32::from(buttons & LEFT != 0)
            + 10 * (i32::from(buttons & R != 0) - i32::from(buttons & L != 0));
        if step == 0 {
            return;
        }
        match self.row {
            0 if !game.missions.is_empty() => c.mission = if c.mission.is_some() { None } else { Some(0) },
            1 => c.player = wrap(c.player, step, game.roster.len()),
            2 => {
                if let Some(mission) = &mut c.mission {
                    *mission = wrap(*mission, step, game.missions.len());
                } else {
                    c.enemy = wrap(c.enemy, step, game.roster.len());
                }
            }
            3 => c.stage = wrap(c.stage, step, game.stages.len()),
            4 => c.skill = wrap(c.skill as usize, step, 16) as u32,
            _ => {}
        }
    }

    fn draw(&self, game: &Game, ui: &mut Ui) {
        let c = self.choice;
        let borg = |i: usize| {
            let id = &game.roster[i];
            let name = &game.index.entries[id].name;
            format!("{:03}    {name}", i + 1)
        };
        let mode = if c.mission.is_some() {
            "Mission battle"
        } else {
            "Versus CPU"
        };
        let mut rows = vec![("Mode", mode.to_owned()), ("Your borg", borg(c.player))];
        if let Some(i) = c.mission {
            let id = &game.missions[i];
            let stage = &game.library.missions[id].battle.stage;
            let name = game.library.stages[stage]
                .name
                .in_languages(["en"])
                .unwrap_or(stage.as_str());
            rows.push((
                "Mission",
                format!("{} / {}    {name}", i + 1, game.missions.len()),
            ));
        } else {
            let id = &game.stages[c.stage];
            let name = game.library.stages[id]
                .name
                .in_languages(["en"])
                .unwrap_or(id.as_str());
            rows.extend([
                ("Opponent", borg(c.enemy)),
                ("Stage", format!("{:02}    {name}", c.stage + 1)),
                ("CPU level", c.skill.to_string()),
            ]);
        }
        ui.begin();
        ui.text(48., 21., 64., "CAPSULE", WHITE);
        ui.text(276., 49., 26., "/  PS VITA", BLUE);
        ui.text(670., 46., 26., "L / R   Skip ten entries", GOLD);
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = 110. + i as f32 * 60.;
            let selected = i == self.row;
            ui.rect(
                [48., y, 864., 54.],
                if selected { [27, 74, 103, 255] } else { DARK },
            );
            if selected {
                ui.rect([48., y, 6., 54.], GOLD);
            }
            ui.text(70., y + 9., 32., label, BLUE);
            ui.text(312., y + 9., 32., value, WHITE);
            if selected {
                ui.text(830., y + 8., 32., "<   >", GOLD);
            }
        }
        ui.text(
            50.,
            443.,
            27.,
            "D-pad   Choose     /     Cross   Start battle     /     Select   Exit",
            WHITE,
        );
        ui.text(50.,489.,23.,"Cross   Jump      Square   Attack      Circle   Special      Triangle   Burst      L / R   Target", BLUE);
    }
}

fn play(game: &Game, choice: Selection, pad: &mut Pad, ui: &mut Ui) -> Result<bool> {
    checkpoint!(
        "Battle requested: player {}, CPU {}, level {}",
        game.roster[choice.player],
        game.roster[choice.enemy],
        choice.skill
    );
    ui.message("Preparing battle", "Loading the stage, models and animations...");
    let mut scene = game.start(choice, unsafe { clock_us() })?;
    checkpoint!("Uploading stage");
    let mut world = World::new(&mut scene);
    checkpoint!("Starting audio");
    let mut audio = crate::audio::Audio::new(&game.library, scene.music);
    checkpoint!("Entering frame loop");
    let mut last = unsafe { clock_us() };
    let mut sample_start = last;
    let mut frames = 0u64;
    let mut ticks = 0u64;
    let mut first_frame = true;
    let mut overlay = false;
    let mut stats = String::new();
    let mut accumulated = 0;
    let mut paused = false;
    let mut pending = 0;
    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    let mut frame = 0;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if pad.pressed & START != 0 {
            paused = !paused;
            checkpoint!("Pause: {paused}");
            scene.battle.forget_presses();
            pending = 0;
            frames = 0;
            ticks = 0;
            sample_start = unsafe { clock_us() };
        }
        let now = unsafe { clock_us() };
        if let Some(outcome) = scene.battle.outcome() {
            let title = match outcome {
                BattleOutcome::Won(0) => "Victory",
                BattleOutcome::Won(_) => "Defeat",
                _ => "Draw",
            };
            ui.message(title, "Cross   Return to battle selection");
            if pad.pressed & CROSS != 0 {
                checkpoint!("Battle result: {outcome:?}");
                return Ok(true);
            }
        } else if paused {
            ui.message(
                "Paused",
                "Start   Resume       Select   Return to battle selection",
            );
            if pad.pressed & SELECT != 0 {
                checkpoint!("Leaving battle");
                return Ok(true);
            }
        } else {
            if pad.pressed & SELECT != 0 {
                overlay = !overlay;
                checkpoint!("Performance overlay: {overlay}");
            }
            // Accumulate integer microseconds times 60 to avoid drift at 59.94 Hz.
            accumulated += now.saturating_sub(last).min(100_000) * 60;
            pending |= pad.pressed;
            while accumulated >= 1_000_000 {
                let held = pad.held;
                pad.held |= pending;
                scene.tick(pad.command())?;
                ticks += 1;
                audio.tick(&game.library, &scene.battle);
                pad.held = held;
                pending = 0;
                accumulated -= 1_000_000;
                if scene.battle.outcome().is_some() {
                    break;
                }
            }
            ui.begin();
            scene.load_visible(&game.library)?;
            world.draw(&mut scene, ui);
            let elapsed = now.saturating_sub(sample_start);
            if elapsed >= 1_000_000 {
                stats = format!(
                    "{} FPS    {} ticks/s",
                    frames * 1_000_000 / elapsed,
                    ticks * 1_000_000 / elapsed
                );
                #[cfg(target_os = "vita")]
                stats.push_str(&format!("    {} MiB free", crate::diagnostics::heap_mb()));
                if overlay {
                    checkpoint!("{stats}");
                }
                frames = 0;
                ticks = 0;
                sample_start = now;
            }
            if overlay {
                ui.rect([12., 12., 360., 34.], DARK);
                ui.text(22., 15., 24., &stats, GOLD);
            }
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if std::env::var_os("CAPSULE_CAPTURE").is_some() {
                frame += 1;
                if frame == 150 {
                    screenshot(ui, "battle.ppm")?;
                    return Ok(false);
                }
            }
            ui.finish();
            if first_frame {
                checkpoint!("First battle frame presented");
                first_frame = false;
            }
            frames += 1;
        }
        last = now;
    }
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
fn screenshot(ui: &Ui, name: &str) -> Result<()> {
    use std::io::Write;
    unsafe extern "C" {
        fn capture(pixels: *mut u8);
    }
    ui.flush();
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

pub fn run(paths: ContentPaths, cache: &Path) -> Result<()> {
    ensure!(unsafe { open_screen() } != 0, "Could not open display");
    checkpoint!("Creating UI and uploading font");
    let mut ui = Ui::new();
    let mut pad = Pad::default();
    ui.message("Capsule", "Reading battle definitions and compiling scripts...");
    checkpoint!("Loading screen presented");
    let result = (|| {
        ensure!(
            paths.disc.is_file(),
            "Copy game.iso or game.rvz into ux0:data/capsule/"
        );
        ensure!(
            cache.is_file(),
            "Missing battle.cvdata. Run the PC preparation tool first."
        );
        Game::load(paths, cache).context("Failed to load Capsule")
    })();
    let game = match result {
        Ok(game) => game,
        Err(error) => {
            report(&error, &mut pad, &mut ui);
            return Err(error);
        }
    };
    let mut menu = Menu {
        choice: game.defaults(),
        row: 0,
    };
    checkpoint!(
        "Menu ready: {} fighters, {} stages, {} missions",
        game.roster.len(),
        game.stages.len(),
        game.missions.len()
    );
    loop {
        pad.read();
        if pad.pressed & (SELECT | QUIT) != 0 {
            break;
        }
        menu.change(&game, pad.pressed);
        menu.draw(&game, &mut ui);
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if std::env::var_os("CAPSULE_CAPTURE").is_some() {
            screenshot(&ui, "menu.ppm")?;
            pad.pressed = CROSS;
        }
        ui.finish();
        if pad.pressed & CROSS != 0 {
            match play(&game, menu.choice, &mut pad, &mut ui) {
                Ok(true) => {}
                Ok(false) => break,
                Err(error) => report(&error, &mut pad, &mut ui),
            }
        }
    }
    Ok(())
}
