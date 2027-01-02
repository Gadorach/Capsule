//! PlayStation Vita frontend and host-side verification.
#[macro_use]
mod diagnostics;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod app;
mod audio;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod burst;
mod cache;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod campaign;
mod game;
#[cfg(all(test, not(target_os = "vita")))]
mod online;
#[cfg(any(target_os = "vita", feature = "preview", test))]
mod pipeline;
#[cfg(vita_debugger)]
mod remote;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod render;
#[cfg(any(not(target_os = "vita"), vita_debugger, feature = "preview"))]
mod room;
#[cfg(all(feature = "server-test", any(vita_debugger, not(target_os = "vita"))))]
mod server_test;
#[cfg(any(target_os = "vita", feature = "preview", test))]
mod visuals;
use capsule_content::library::ContentPaths;
use std::path::{Path, PathBuf};

fn paths(disc: PathBuf, content: &str) -> ContentPaths {
    ContentPaths {
        content: content.into(),
        disc,
        modifications: vec![],
        languages: vec!["en".into()],
        choices: Default::default(),
        shared: None,
        carried: vec![],
    }
}

#[cfg(target_os = "vita")]
fn main() {
    // The default newlib main stack is too small for script and model decoding.
    unsafe extern "C" {
        fn run_on_stack(entry: extern "C" fn(i32) -> i32) -> i32;
    }
    extern "C" fn entry(_: i32) -> i32 {
        let root = Path::new("ux0:data/capsule");
        let _ = std::fs::create_dir_all(root);
        std::panic::set_hook(Box::new(|info| {
            let _ = std::fs::write("ux0:data/capsule/panic.txt", info.to_string());
            checkpoint!("PANIC: {info}");
        }));
        checkpoint!(
            "Rust entry: build {}",
            option_env!("CAPSULE_BUILD").unwrap_or("local")
        );
        let disc = ["game.iso", "game.gcm", "game.rvz", "game.ciso", "game.gcz"]
            .into_iter()
            .map(|name| root.join(name))
            .find(|path| path.is_file())
            .unwrap_or_else(|| root.join("game.iso"));
        checkpoint!("Disc path: {}", disc.display());
        if let Err(error) = app::run(paths(disc, "app0:content"), &root.join("battle.cvdata")) {
            let _ = std::fs::write(root.join("error.txt"), format!("{error:#}"));
            checkpoint!("Application error: {error:#}");
            return 1;
        }
        checkpoint!("Clean exit");
        0
    }
    unsafe {
        run_on_stack(entry);
    }
}

#[cfg(not(target_os = "vita"))]
fn main() -> anyhow::Result<()> {
    use capsule_simulation::input::UnitCommand;
    let args: Vec<_> = std::env::args_os().collect();
    #[cfg(feature = "server-test")]
    if args.len() == 3 && args[1] == "server-test" {
        return server_test::host(Path::new(&args[2]));
    }
    #[cfg(feature = "server-test")]
    if args.len() == 5 && (args[1] == "room-host" || args[1] == "room-guest") {
        let server = server_test::Server::read(Path::new(&args[4]))?;
        let game = game::Game::load(paths(PathBuf::from(&args[2]), "content"), Path::new(&args[3]))?;
        return server_test::duel::run(game, server, args[1] == "room-guest");
    }
    anyhow::ensure!(
        args.len() == 4,
        "Usage: capsule_vita prepare|movies|check|sweep|bench|barrage|attract|room|room_join DISC CACHE"
    );
    let paths = paths(PathBuf::from(&args[2]), "content");
    let cache = Path::new(&args[3]);
    #[cfg(feature = "preview")]
    if args[1] == "preview" {
        return app::run(paths, cache);
    }
    if args[1] == "prepare" {
        cache::prepare(&paths, cache)?;
        return Ok(());
    }
    if args[1] == "movies" {
        use anyhow::Context as _;
        let (library, _) = cache::load(paths, cache)?;
        let root = PathBuf::from(
            std::env::var_os("CAPSULE_MOVIE_DIR").context("Set CAPSULE_MOVIE_DIR to a private directory")?,
        )
        .join(library.assets.disc().image.game_id().to_string());
        std::fs::create_dir_all(&root)?;
        for film in ["opening", "ending"] {
            let recording = &library.films.get(&film.parse()?).context("Unknown film")?.file;
            let mut source = library.assets.open(recording)?;
            let path = root.join(format!("{film}.sfd"));
            let mut dest = std::fs::File::create_new(&path)?;
            let count = std::io::copy(&mut source, &mut dest)?;
            dest.sync_all()?;
            println!("{}: {count} bytes", path.display());
        }
        return Ok(());
    }
    if args[1] == "room" || args[1] == "room_join" {
        return room::check(game::Game::load(paths, cache)?, args[1] == "room_join");
    }
    if args[1] == "attract" {
        #[cfg(feature = "preview")]
        return game::demonstration::benchmark(&game::Game::load(paths, cache)?);
        #[cfg(not(feature = "preview"))]
        anyhow::bail!("attract requires --features preview");
    }
    anyhow::ensure!(
        args[1] == "check" || args[1] == "sweep" || args[1] == "bench" || args[1] == "barrage",
        "Unknown command"
    );
    let game = game::Game::load(paths, cache)?;
    println!(
        "{} borgs, {} stages, {} missions",
        game.roster.len(),
        game.stages.len(),
        game.missions.len()
    );
    if args[1] == "barrage" {
        return barrage(&game);
    }
    if args[1] == "bench" {
        use capsule_simulation::battle::UnitThreads;
        anyhow::ensure!(game::parallel_available(), "Failed to start simulation worker");
        let mut choice = game.defaults();
        choice.mission = Some(0);
        let player = std::env::var("CAPSULE_PLAYER").unwrap_or_else(|_| "pl062a".into());
        choice.player = game
            .roster
            .iter()
            .position(|p| p.as_str() == player)
            .ok_or_else(|| anyhow::anyhow!("Unknown player"))?;
        let mut expected = None;
        let idle = std::env::var("CAPSULE_IDLE_TICKS")
            .ok()
            .map(|s| s.parse::<u32>())
            .transpose()?;
        let seed = std::env::var("CAPSULE_SEED")
            .ok()
            .map(|s| s.parse::<u64>())
            .transpose()?
            .unwrap_or(99_399_340);
        anyhow::ensure!(idle != Some(0), "CAPSULE_IDLE_TICKS must be positive");
        for (native, mode) in [
            (false, UnitThreads::One),
            (false, parallel_mode()),
            (true, UnitThreads::One),
            (true, parallel_mode()),
        ] {
            let mut scene = game.start_with_updates(choice, seed, native)?;
            scene.battle.set_threads(mode);
            for i in 0..idle.unwrap_or(1800) {
                scene.tick(if idle.is_some() {
                    UnitCommand::default()
                } else {
                    UnitCommand {
                        attack: i % 25 < 4,
                        special: i % 120 < 4,
                        jump: i % 180 < 12,
                        stick: game::stick(127, 32),
                        ..Default::default()
                    }
                })?;
                if scene.battle.outcome().is_some() {
                    break;
                }
            }
            let digest = scene.battle.digest();
            println!(
                "native={native} parallel={} {} digest={digest:x}",
                mode != UnitThreads::One,
                scene.timing
            );
            anyhow::ensure!(
                *expected.get_or_insert(digest) == digest,
                "Scripted and native runs must agree in both thread modes"
            );
        }
        return Ok(());
    }
    if args[1] == "sweep" {
        let mut failed = 0;
        for i in 0..game.missions.len().max(game.roster.len()) {
            let mut choice = game.defaults();
            choice.player = i % game.roster.len();
            choice.stage = i % game.stages.len();
            choice.mission = (i < game.missions.len()).then_some(i);
            let result = game.start(choice, 1).and_then(|mut scene| {
                for _ in 0..5 {
                    scene.tick(UnitCommand::default())?;
                    scene.load_visible(&game.library)?;
                }
                Ok(())
            });
            if let Err(error) = result {
                eprintln!("Selection {i}: {error:#}");
                failed += 1;
            }
        }
        anyhow::ensure!(failed == 0, "{failed} selections failed");
        return Ok(());
    }
    for mission in [None, Some(0)] {
        let mut choice = game.defaults();
        choice.mission = mission;
        let mut scene = game.start(choice, 1)?;
        println!(
            "{mission:?} stage {} meshes, {} textures, {} models",
            scene.stage.meshes.len(),
            scene.stage.textures.len(),
            scene.models.len()
        );
        let mut hits = 0;
        let mut audio = audio::Audio::new(&game.library, scene.music);
        let mut effects = 0;
        for i in 0..5400 {
            scene.tick(UnitCommand {
                attack: i % 20 < 5,
                special: i % 120 < 4,
                jump: i % 180 < 12,
                stick: game::stick(127, 32),
                ..Default::default()
            })?;
            hits += scene.battle.hits().len();
            scene.load_visible(&game.library)?;
            effects += audio.tick(&scene);
            if scene.battle.outcome().is_some() {
                break;
            }
        }
        println!(
            "{hits} hits, {effects} sound effects, outcome {:?}",
            scene.battle.outcome()
        );
        println!("{}", scene.timing);
        anyhow::ensure!(hits > 0, "No combat occurred");
        anyhow::ensure!(scene.battle.outcome().is_some(), "Battle did not finish");
        anyhow::ensure!(effects > 0, "No disc sound effects decoded");
    }
    Ok(())
}

#[cfg(not(target_os = "vita"))]
fn parallel_mode() -> capsule_simulation::battle::UnitThreads {
    use capsule_simulation::battle::UnitThreads;
    if rayon::current_num_threads() == 3 && std::env::var_os("CAPSULE_FULL_AI").is_none() {
        UnitThreads::PairedAi
    } else {
        UnitThreads::Several
    }
}

#[cfg(not(target_os = "vita"))]
fn barrage_command(i: u32) -> capsule_simulation::input::UnitCommand {
    capsule_simulation::input::UnitCommand {
        attack: i % 120 < 105,
        special: i % 240 >= 185,
        jump: i % 180 < 70,
        ..Default::default()
    }
}

#[cfg(not(target_os = "vita"))]
fn barrage(game: &game::Game) -> anyhow::Result<()> {
    use capsule_simulation::battle::{BattleEvent, UnitThreads};
    let beam = std::env::var_os("CAPSULE_BEAM").is_some();
    let seed = std::env::var("CAPSULE_SEED")
        .ok()
        .map(|s| s.parse::<u64>())
        .transpose()?
        .unwrap_or(284_857_219);
    let ticks = std::env::var("CAPSULE_TICKS")
        .ok()
        .map(|s| s.parse::<u32>())
        .transpose()?
        .unwrap_or(1200);
    anyhow::ensure!(ticks > 0, "CAPSULE_TICKS must be positive");
    let mut choice = game.defaults();
    if let Ok(course) = std::env::var("CAPSULE_CHALLENGE") {
        let (length, round) = course
            .split_once(':')
            .ok_or_else(|| anyhow::anyhow!("Use CAPSULE_CHALLENGE=5:1, 10:1 or 15:1"))?;
        let length = length.parse::<usize>()?;
        let round = round.parse::<usize>()?;
        let index = [5, 10, 15]
            .iter()
            .position(|&n| length == n)
            .ok_or_else(|| anyhow::anyhow!("Unknown course"))?;
        anyhow::ensure!((1..=game.rounds(index)?).contains(&round), "Unknown round");
        choice.challenge = Some((index, round - 1));
    } else {
        choice.mission = Some(0);
    }
    let player =
        std::env::var("CAPSULE_PLAYER").unwrap_or_else(|_| if beam { "pl062a" } else { "pl0102" }.into());
    choice.player = game
        .roster
        .iter()
        .position(|p| p.as_str() == player)
        .ok_or_else(|| anyhow::anyhow!("unknown fighter"))?;
    anyhow::ensure!(game::parallel_available(), "simulation worker");
    println!("Simulation pool: {} workers", rayon::current_num_threads());
    let phases = std::env::var_os("CAPSULE_PHASES").is_some();
    let mut expected = None;
    #[cfg(feature = "preview")]
    let render = std::env::var_os("CAPSULE_CAPTURE").is_some();
    for (native, mode) in [
        (false, UnitThreads::One),
        (true, UnitThreads::One),
        (true, parallel_mode()),
    ] {
        let mut scene = game.start_with_updates(choice, seed, native)?;
        if choice.challenge.is_some() {
            for (id, unit) in scene.battle.units() {
                let squad: Vec<_> = std::iter::once(unit.spawn())
                    .chain(scene.battle.waiting(id))
                    .map(|s| s.profile.id.as_str())
                    .collect();
                println!("Team {}: {squad:?}", unit.spawn().team);
            }
        }
        scene.battle.set_threads(mode);
        let mut groups = [(0u64, 0u64, 0u64, 0u64); 5];
        let mut peak = 0;
        let mut hits = 0;
        let mut beam_ticks = 0;
        let mut beam_hits = 0;
        let mut contact = crate::diagnostics::Simulation::default();
        let mut checks = Vec::new();
        #[cfg(feature = "preview")]
        let mut preview = if render && mode != UnitThreads::One {
            Some(app::BarragePreview::new(game, &mut scene)?)
        } else {
            None
        };
        for i in 0..ticks {
            let command = if beam {
                capsule_simulation::input::UnitCommand {
                    special: i % 300 < 165,
                    ..Default::default()
                }
            } else {
                barrage_command(i)
            };
            let before = scene.timing;
            let start = diagnostics::micros();
            scene.tick(command)?;
            let elapsed = diagnostics::micros() - start;
            if choice.challenge.is_some() && i % 60 == 59 {
                checks.push((i, scene.battle.digest()));
            }
            if phases {
                let mut delta = crate::diagnostics::Simulation::default();
                delta.add_tick(scene.timing, before);
                println!("phase={} {delta}", i + 1);
            }
            let arrivals = scene
                .battle
                .events()
                .iter()
                .filter(|e| matches!(e, BattleEvent::Arrived { .. }))
                .count();
            if arrivals > 0 {
                println!("Wave tick={} arrivals={arrivals} us={elapsed}", i + 1);
                checks.push((i, scene.battle.digest()));
            }
            let count = scene.battle.projectiles().len();
            hits += scene.battle.hits().len();
            if beam {
                let ray = scene
                    .battle
                    .projectiles()
                    .iter()
                    .any(|s| s.definition().is_some_and(|d| d.ray.is_some()));
                if ray {
                    beam_ticks += 1;
                    if !scene.battle.hits().is_empty() {
                        beam_hits += scene.battle.hits().len();
                        contact.add_tick(scene.timing, before);
                    }
                }
                if i % 60 == 59 || ray && !scene.battle.hits().is_empty() {
                    checks.push((i, scene.battle.digest()));
                }
            }
            peak = peak.max(count);
            let bucket = match count {
                0 => 0,
                1..=3 => 1,
                4..=7 => 2,
                8..=15 => 3,
                _ => 4,
            };
            let group = &mut groups[bucket];
            group.0 += 1;
            group.1 += elapsed;
            group.2 += count as u64;
            group.3 += scene.battle.effects().len() as u64;
            #[cfg(feature = "preview")]
            if let Some(preview) = &mut preview {
                preview.sample(game, &scene)?;
            }
            if scene.battle.outcome().is_some() {
                break;
            }
        }
        let digest = scene.battle.digest();
        if beam {
            println!("Held beam: {beam_ticks} ticks, {beam_hits} hits; contact: {contact}");
            anyhow::ensure!(beam_hits > 0, "No sustained beam contact");
        }
        let result = (digest, peak, hits, beam_ticks, beam_hits, checks);
        anyhow::ensure!(
            expected.get_or_insert_with(|| result.clone()) == &result,
            "Barrage changed with rule evaluation or worker count"
        );
        anyhow::ensure!(peak > 0, "No projectiles were fired");
        println!(
            "{player} native={native} parallel={} peak={peak} hits={hits} {} digest={:x}",
            mode != UnitThreads::One,
            scene.timing,
            digest
        );
        for (n, elapsed, shots, effects) in groups {
            if n > 0 {
                println!(
                    "{n} samples shots={:.1} effects={:.1} us/tick={}",
                    shots as f64 / n as f64,
                    effects as f64 / n as f64,
                    elapsed / n
                );
            }
        }
    }
    Ok(())
}
