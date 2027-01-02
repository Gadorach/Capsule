//! Short multiplayer runs with either a simulated relay or a pinned server.
use super::*;
use crate::room::local::JOIN_TICK;
use crate::room::{self, Duel, SEED, TICKS};
use capsule_screen::input::{ScreenButton, ScreenButtons};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    First,
    Second,
    Join,
    PlayFirst,
    PlaySecond,
    #[cfg(all(vita_debugger, feature = "server-test"))]
    Server {
        guest: bool,
        controller: bool,
    },
}

enum Source {
    Local(Box<room::local::Pair>),
    #[cfg(all(vita_debugger, feature = "server-test"))]
    Server(Box<crate::server_test::duel::Client>),
}

#[cfg(all(vita_debugger, feature = "server-test"))]
fn waiting(ui: &mut Ui, status: &str, cancel: &str) {
    ui.begin();
    ui.overlay([5, 23, 46, 255]);
    ui.centred(480., 135., 42., "CAPSULE SERVER TEST", GOLD);
    ui.centred(480., 231., 30., status, WHITE);
    ui.centred(480., 341., 25., cancel, BLUE);
    ui.finish();
}

fn screen_buttons(pad: &Pad) -> ScreenButtons {
    use ScreenButton as B;
    let [x, y] = pad.axes;
    let mut buttons = ScreenButtons::from_iter(
        [
            (CROSS, B::Confirm),
            (CIRCLE, B::Cancel),
            (START, B::Start),
            (SQUARE, B::Extra),
            (TRIANGLE, B::Other),
            (SELECT, B::Detail),
            (L, B::Previous),
            (R, B::Next),
            (UP, B::CrossUp),
            (DOWN, B::CrossDown),
            (LEFT, B::CrossLeft),
            (RIGHT, B::CrossRight),
        ]
        .into_iter()
        .filter_map(|(mask, button)| (pad.held & mask != 0).then_some(button)),
    );
    buttons.extend(
        [
            (UP, y < 60, B::Up),
            (DOWN, y > 196, B::Down),
            (LEFT, x < 60, B::Left),
            (RIGHT, x > 196, B::Right),
        ]
        .into_iter()
        .filter_map(|(mask, stick, button)| (stick || pad.held & mask != 0).then_some(button)),
    );
    buttons
}

pub(super) fn run(
    game: &mut Game,
    ui: &mut Ui,
    pad: &mut Pad,
    levels: crate::audio::Cue,
    mode: Mode,
) -> Result<bool> {
    let (local, playing, online) = match mode {
        #[cfg(all(vita_debugger, feature = "server-test"))]
        Mode::Server { guest, controller } => (usize::from(guest), controller, true),
        _ => (
            usize::from(matches!(mode, Mode::Second | Mode::Join | Mode::PlaySecond)),
            matches!(mode, Mode::PlayFirst | Mode::PlaySecond),
            false,
        ),
    };
    let player = local + 1;
    let kind = if online { "Server room" } else { "Local room" };
    blackout(ui);
    #[cfg(target_os = "vita")]
    crate::diagnostics::request_clocks();
    checkpoint!(
        "{kind}: opening {} player={player} controller={playing}",
        game.library.assets.disc().image.game_id()
    );
    let (plan, deployment) = room::plan(game)?;
    let mut scene = game.deploy(plan.clone(), deployment, true)?;
    let mut world = World::spectator(&mut scene, &game.library)?;
    let shelf = room::shelf(game, |panel| world.bake_panel(panel))?;
    let mut pair = if online {
        None
    } else {
        Some(Box::new(room::local::Pair::new(game)?))
    };
    let mut frame = Frame::default();
    let mut history = Default::default();
    let mut checks = Vec::new();
    let (mut duel, music) = if let (Mode::Join, Some(pair)) = (mode, &mut pair) {
        ui.message(
            "Local room check",
            "Restoring the battle and replaying missed inputs...",
        );
        let start = micros();
        let mut duel = pair.join(&shelf, scene, &plan)?;
        let music = duel.music();
        for tick in 1..=JOIN_TICK {
            pad.read();
            if pad.pressed & (CIRCLE | QUIT) != 0 {
                checkpoint!("Local room: cancelled at {tick} during catch-up");
                return Ok(pad.pressed & QUIT == 0);
            }
            let before = duel.advances;
            ensure!(pair.catch_up(&mut duel)?, "Missing history at tick {tick}");
            if duel.advances != before {
                frame.capture(&duel.scene, &mut history);
            }
            if tick % 120 == 0 {
                checks.push((tick, duel.digest(), duel.scene.battle.digest()));
            }
            if tick % 30 == 0 {
                ui.message(
                    "Local room check",
                    &format!("Replaying missed inputs   {tick} / {JOIN_TICK}"),
                );
            }
        }
        ensure!(
            !pair.catch_up(&mut duel)? && duel.pause() == Some((38, 1, 1)),
            "Invalid room history"
        );
        world.load_visible(&frame, &game.library)?;
        checkpoint!(
            "Local room: caught up to {JOIN_TICK} in {} us, session={:016x}",
            micros() - start,
            duel.digest()
        );
        (duel, music)
    } else {
        let duel = Duel::open(&shelf, scene, local, SEED, room::arguments()?)?;
        let music = duel.music();
        (duel, music)
    };
    world.prepare_names(&duel.scene, &game.library, Some(&plan), None);
    world.prepare_reserves(&duel.scene, &game.library, None)?;
    let skipped = duel.ticks();
    let frames = TICKS - skipped;
    let mut total = 0;
    let mut peak = 0;
    let mut peak_tick = 0;
    let mut peak_times = [0; 4];
    let mut totals = [0u64; 4];
    let mut over_budget = 0;
    let mut status = String::new();
    #[cfg(vita_debugger)]
    let mut display_us = 0;
    crate::game::check_memory()?;
    let prepared = crate::audio::Prepared::load(&game.library, music).with_cue(levels);
    // The test plan is fixed. Finish the expensive disc and shader work
    // before announcing readiness so the opening inputs can be acknowledged.
    let mut source = match mode {
        #[cfg(all(vita_debugger, feature = "server-test"))]
        Mode::Server { guest, .. } => {
            use crate::server_test::{Server, duel::Client};
            let server = Server::requested()?;
            let mut client = Box::new(Client::new(game, server, guest)?);
            let mut last = "";
            loop {
                pad.read();
                if pad.pressed & (CIRCLE | QUIT) != 0 {
                    return Ok(pad.pressed & QUIT == 0);
                }
                if let Some(voices) = client.gather()? {
                    duel.agree_voices(voices)?;
                    break;
                }
                if last != client.status() {
                    last = client.status();
                    checkpoint!("Server room: {last}");
                }
                waiting(ui, last, "Circle   Cancel");
            }
            // Desktop starts loading its GameSession after joining. Leave
            // the battle clock and audio stopped until its first input.
            let start = micros();
            let sample = playing.then(|| {
                let neutral = Pad {
                    axes: pad.axes,
                    ..Default::default()
                };
                duel.local_input(neutral.command(), screen_buttons(&neutral))
            });
            while !client.primed(sample.as_ref())? {
                waiting(ui, "Waiting for the other player...", "Circle   Cancel");
                pad.read();
                if pad.pressed & (CIRCLE | QUIT) != 0 {
                    return Ok(pad.pressed & QUIT == 0);
                }
            }
            checkpoint!("Server room: first peer input after {} us", micros() - start);
            Source::Server(client)
        }
        _ => Source::Local(pair.context("Missing local pair")?),
    };
    let completed = std::thread::scope(|scope| -> Result<bool> {
        let mut audio = prepared.start(&game.library);
        audio.enable_voices(scope, &game.library);
        if duel.pause().is_some() {
            audio.hush(true);
        }
        #[cfg(vita_debugger)]
        let trace = crate::remote::Trace::room();
        #[cfg(vita_debugger)]
        let display_start = micros();
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        let mut audible = 0;
        let mut held_at_entry = pad.held;
        for tick in skipped + 1..=TICKS {
            pad.read();
            let exit = if playing { SELECT } else { CIRCLE };
            if pad.pressed & (exit | QUIT) != 0 {
                checkpoint!("{kind}: cancelled at {tick}");
                return Ok(false);
            }
            #[cfg(vita_debugger)]
            trace.step(1, frame.units.len());
            let start = micros();
            let sample = if playing {
                held_at_entry &= pad.held;
                let controller = Pad {
                    held: pad.held & !held_at_entry,
                    axes: pad.axes,
                    ..Default::default()
                };
                Some(duel.local_input(controller.command(), screen_buttons(&controller)))
            } else {
                None
            };
            let input = match &mut source {
                Source::Local(pair) => {
                    let [input, _] = if let Some(sample) = sample {
                        let mut partner = room::input(1 - local, tick);
                        partner.buttons = 0;
                        let mut samples = [sample, partner];
                        samples.swap(0, local);
                        pair.next_with(tick, samples)?
                    } else {
                        pair.next(tick)?
                    };
                    input
                }
                #[cfg(all(vita_debugger, feature = "server-test"))]
                Source::Server(client) => loop {
                    if let Some(input) = client.next(sample.as_ref())? {
                        break input;
                    }
                    if micros() - start > 250_000 {
                        waiting(
                            ui,
                            client.status(),
                            if playing { "Select   Exit" } else { "Circle   Exit" },
                        );
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    pad.read();
                    if pad.pressed & (exit | QUIT) != 0 {
                        return Ok(false);
                    }
                },
            };
            let previous = duel.advances;
            if duel.advance(input)?.is_some() {
                ensure!(playing || online, "Unexpected screen change at tick {tick}");
                checkpoint!("{kind}: controller test ended at {tick}");
                return Ok(false);
            }
            #[cfg(all(vita_debugger, feature = "server-test"))]
            if let Source::Server(client) = &mut source {
                client.compare(&duel)?;
            }
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if playing && std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("online") && tick == 280 {
                ensure!(duel.pause() == Some((38, local, 1)), "Wrong controller in pause");
            }
            let us = micros() - start;
            total += us;
            let [simulation, screen, voices] = duel.times;
            let times = [us - simulation - screen - voices, simulation, screen, voices];
            for (sum, time) in totals.iter_mut().zip(times) {
                *sum += time;
            }
            if us > peak {
                peak = us;
                peak_tick = tick;
                peak_times = times;
            }
            over_budget += u32::from(us > 16_666);
            audio.play_room(&mut duel);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            {
                let mut frames = [[0.; 2]; 800];
                audio.render_samples(&mut frames);
                audible += usize::from(frames.iter().flatten().any(|sample| sample.abs() > 0.0001));
            }
            if tick % 120 == 0 {
                checks.push((tick, duel.digest(), duel.scene.battle.digest()));
            }
            #[cfg(vita_debugger)]
            let timing = frame.timing;
            if duel.advances != previous {
                frame.capture(&duel.scene, &mut history);
            }
            #[cfg(vita_debugger)]
            {
                trace.step(2, frame.units.len());
                trace.sample(&frame, timing);
            }
            if duel.advances != previous {
                world.load_visible(&frame, &game.library)?;
            }
            #[cfg(vita_debugger)]
            trace.step(3, 0);
            ui.begin();
            world.draw(&frame);
            #[cfg(vita_debugger)]
            trace.graphics(&frame, &world, 1);
            if let Some((age, port, row)) = duel.pause() {
                world.pause(age, port, row, None);
            }
            if tick == skipped + 1 || tick % 15 == 0 {
                status = if online {
                    let exit = if playing { "Select" } else { "Circle" };
                    format!("Server test   {player}P   {tick}/{TICKS}    {exit}: Exit")
                } else if playing {
                    format!("Offline test   {player}P   {tick}/{TICKS}    Start: Pause   Select: Exit")
                } else {
                    format!(
                        "Local room  {player}P   {tick}/{TICKS}    {:.2} ms/tick    Circle: Exit",
                        total as f32 / (tick - skipped) as f32 / 1000.
                    )
                };
            }
            ui.rect([247., 495., 466., 36.], DARK);
            ui.centred(480., 501., 21., &status, WHITE);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if matches!(
                std::env::var("CAPSULE_CAPTURE").as_deref(),
                Ok("room" | "room_guest" | "room_join")
            ) && matches!(tick, 120 | 280 | 281 | 450)
            {
                screenshot(ui, &format!("room-{tick}.ppm"))?;
            }
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if playing
                && matches!(tick, 200 | 280 | 350)
                && std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("online")
            {
                screenshot(ui, &format!("controller-{player}-{tick}.ppm"))?;
            }
            ui.flush();
            #[cfg(vita_debugger)]
            trace.step(4, 0);
            unsafe { crate::render::present() }
            #[cfg(vita_debugger)]
            trace.step(0, 0);
        }
        #[cfg(vita_debugger)]
        {
            display_us = micros().saturating_sub(display_start);
        }
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        checkpoint!("Local room: music={music:?} audible_ticks={audible}");
        Ok(true)
    })?;
    if !completed {
        return Ok(pad.pressed & QUIT == 0);
    }
    #[cfg(all(vita_debugger, feature = "server-test"))]
    if let Source::Server(client) = &mut source {
        while !client.finish()? {
            waiting(ui, client.status(), "Select   Exit");
            pad.read();
            if pad.pressed & (SELECT | QUIT) != 0 {
                return Ok(pad.pressed & QUIT == 0);
            }
        }
        checkpoint!("Server room: {}", client.status());
    }
    drop(source);
    for (tick, session, battle) in checks {
        checkpoint!("{kind}: tick={tick} session={session:016x} battle={battle:016x}");
    }
    let avg = total / u64::from(frames);
    #[cfg(vita_debugger)]
    checkpoint!(
        "{kind}: player={player} frames={frames} elapsed_us={display_us} fps={:.2}",
        f64::from(frames) * 1_000_000. / display_us.max(1) as f64
    );
    checkpoint!(
        "{kind}: mean tick us [input, battle, screen, voices]={:?}",
        totals.map(|n| n / u64::from(frames))
    );
    checkpoint!("{kind}: slowest tick us [input, battle, screen, voices]={peak_times:?}");
    checkpoint!(
        "{kind}: ticks={} advances={} paused={} speaking={} mean_us={avg} peak_us={peak} peak_tick={peak_tick} over_budget={over_budget}",
        duel.ticks(),
        duel.advances,
        duel.pauses,
        duel.speaking
    );
    ensure!(
        duel.ticks() == TICKS
            && duel.pauses + duel.advances == TICKS
            && (playing || online || duel.pauses == 45),
        "Unexpected room clock"
    );
    let summary = format!(
        "{TICKS} screen ticks    {} battle ticks    {} paused\n{frames} displayed    {skipped} replayed silently\nInputs, simulation and scripts: {avg} us/tick   Peak: {peak} us\n{over_budget} ticks over 16.67 ms    Slowest: tick {peak_tick}\nSession: {:016x}",
        duel.advances,
        duel.pauses,
        duel.digest()
    );
    loop {
        ui.begin();
        ui.centred(
            480.,
            101.,
            44.,
            if online {
                "Server battle test"
            } else {
                "Local room check"
            },
            BLUE,
        );
        for (i, line) in summary.lines().enumerate() {
            ui.centred(480., 196. + 42. * i as f32, 26., line, WHITE);
        }
        ui.centred(
            480.,
            426.,
            24.,
            if online {
                "Five checkpoints matched    /    Cross or Circle to return"
            } else {
                "Offline test complete    /    Cross or Circle to return"
            },
            GOLD,
        );
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(
            std::env::var("CAPSULE_CAPTURE").as_deref(),
            Ok("room" | "room_guest" | "room_join")
        ) {
            screenshot(ui, "room-summary.ppm")?;
        }
        ui.finish();
        pad.read();
        if pad.pressed & (CROSS | CIRCLE | QUIT) != 0 {
            return Ok(pad.pressed & QUIT == 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn room_pad_keeps_battle_controls_and_distinguishes_stick_from_dpad() {
        let mut pad = Pad {
            axes: [128, 128],
            ..Default::default()
        };
        pad.update(SQUARE | START | UP);
        let buttons = screen_buttons(&pad);
        assert!(pad.command().attack && !pad.command().special);
        assert!(buttons.contains(ScreenButton::Start) && buttons.contains(ScreenButton::Up));
        assert!(buttons.contains(ScreenButton::CrossUp));
        pad.update(CIRCLE);
        pad.axes[1] = 255;
        let buttons = screen_buttons(&pad);
        assert!(pad.command().special && !pad.command().attack);
        assert!(buttons.contains(ScreenButton::Cancel) && buttons.contains(ScreenButton::Down));
        assert!(!buttons.contains(ScreenButton::CrossDown));
    }
}
