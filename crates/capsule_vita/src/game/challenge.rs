//! Single-player course draws, following challenge_rounds.rhai.
use super::*;
use capsule_content::definition::battle::TimeOut;

impl Game {
    pub(crate) fn table(&self, name: &str) -> Result<&capsule_content::definition::TableDefinition> {
        self.library
            .free_tables
            .get(&name.parse()?)
            .with_context(|| format!("Missing {name}"))
    }
    pub(crate) fn field(&self, name: &str, row: usize, key: &str) -> Result<&toml::Value> {
        self.table(name)?
            .rows
            .get(row)
            .and_then(|r| r.get(key))
            .with_context(|| format!("{name}[{row}].{key}"))
    }
    pub fn rounds(&self, course: usize) -> Result<usize> {
        Ok(self
            .field("challenge_rounds", course, "rounds")?
            .as_integer()
            .context("Course length")? as usize)
    }
    pub(super) fn challenge(
        &self,
        plan: &mut BattlePlan,
        course: usize,
        round: usize,
        mut seed: u64,
    ) -> Result<()> {
        let rounds = self.rounds(course)?;
        ensure!(round < rounds, "Course finished");
        let mut pick = |len: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (seed >> 32) as usize % len.max(1)
        };
        let number = |name: &str, key: &str, i: usize| -> Result<usize> {
            let v = self
                .field(name, course, key)?
                .get(i)
                .and_then(toml::Value::as_integer)
                .context("Course value")?;
            Ok(usize::try_from(v)?)
        };
        let stages = &self.table("challenge_stages")?.rows;
        let number_stage = stages
            .get(pick(stages.len()))
            .and_then(|row| row.get("stage"))
            .and_then(toml::Value::as_integer)
            .context("Course stage")? as u32;
        let (id, stage) = self
            .library
            .stages
            .iter()
            .find(|(_, s)| s.number == Some(number_stage))
            .context("Stage number")?;
        plan.stage = stage.by_time.get(pick(stage.by_time.len())).unwrap_or(id).clone();
        let obstacles = self.library.stages[&plan.stage].obstacles.len();
        plan.obstacles = (obstacles > 0).then(|| pick(obstacles));
        plan.ending.time = Some(18000);
        plan.ending.time_out = Some(TimeOut::Draw);
        // battle_musics.rhai uses one-based rounds. The last battle
        // overrides the periodic selection. Keep exactly one draw here.
        let settings = &self.table("challenge_music")?.values;
        let period = settings
            .get("period")
            .and_then(toml::Value::as_integer)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n > 0)
            .context("Challenge music period")?;
        let key = if round + 1 == rounds {
            "last"
        } else if (round + 1).is_multiple_of(period) {
            "at_period"
        } else {
            "usual"
        };
        let list = settings
            .get(key)
            .and_then(toml::Value::as_str)
            .context("Challenge music table")?;
        plan.music = Some(self.music_at(list, pick(self.table(list)?.rows.len()))?);
        for (side, team) in plan.teams.iter_mut().enumerate() {
            let ours = side == 0;
            team.only_players_cost = ours;
            team.halves_machine = ours;
            team.outlives_squads = ours;
            team.handicap = Some(number("challenge_handicaps", "sides", side)?);
            team.commanders.retain(|c| c.is_player);
            let name = if ours { "ally" } else { "rival" };
            let value = |kind: &str, i| number(&format!("challenge_{name}_{kind}"), "values", i);
            let first = pick(4);
            for _ in team.commanders.len()..2 {
                let mut energy = value("energies", round)?;
                let mut squad = Vec::new();
                for _ in 0..value("counts", round)? {
                    let group = value("groups", round * 4 + pick(4))?;
                    let key: Id = format!("group_{group:02}").parse()?;
                    let list = &self.library.groups.get(&key).context("Course group")?.borgs;
                    let borg = list.get(pick(list.len())).context("Empty course group")?.clone();
                    let cost = self.index.normal_cost(&borg)? as usize * 2 / 3;
                    let Some(left) = energy.checked_sub(cost) else {
                        break;
                    };
                    energy = left;
                    squad.push(SquadMember {
                        borg,
                        colour: Some("normal".into()),
                        level: Some(0),
                        health: None,
                    });
                }
                if !squad.is_empty() {
                    team.commanders.push(CommanderPlan {
                        skill: number("challenge_skills", "sides", side)? as u32,
                        squad,
                        ..Default::default()
                    });
                }
            }
            ensure!(!team.commanders.is_empty(), "No opponents for this round");
            for (i, c) in team.commanders.iter_mut().enumerate() {
                let row = (number_stage as usize * 2 + side) * 4 + (first + i) % 4;
                let place: [f32; 2] = self.field("versus_starts", row, "place")?.clone().try_into()?;
                c.start.place = Place::At([place[0], 0., place[1]]);
                c.start.keeps_to_stage = true;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn cancelling_profile_prefetch_releases_the_reader() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let seed = 65_339_132;
        let plan = game.setup(
            Selection {
                challenge: Some((0, 0)),
                ..game.defaults()
            },
            seed,
        )?;
        let (start, ()) = game.begin_deployment(plan, seed, true, || true, |_, _| ())?;
        let reads = std::cell::Cell::new(0);
        let failure = game.deploy_fighters(start, None, || {
            reads.set(reads.get() + 1);
            reads.get() <= 2
        });
        assert_eq!(
            failure.err().context("Expected cancellation")?.to_string(),
            "Battle load cancelled"
        );
        assert_eq!(reads.get(), 3);
        game.index.borg(&game.roster[0])?;
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn profile_fighter_loading() -> Result<()> {
        use capsule_disc::container::{PzzDirectory, decompress};
        use capsule_model::source::{Decode, SourceFile};
        use std::time::{Duration, Instant};

        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let assets = &game.library.assets;
        let disc = assets.disc();
        let mut bytes = [0u64; 5];
        let mut spent = [Duration::ZERO; 4];
        let mut files = BTreeSet::new();
        for id in &game.roster {
            let borg = game.index.borg(id)?;
            let key = &borg.appearances[&borg.default_colour];
            let Some(index) = key.entry else { continue };
            if !files.insert((key.file.clone(), index)) {
                continue;
            }
            let archive = disc
                .archives
                .iter()
                .find_map(|a| a.entry(key.file.as_str()))
                .context("archive")?;
            let start = Instant::now();
            let header = disc.image.read(archive.offset, PzzDirectory::SIZE as u64)?;
            let entry = PzzDirectory::parse(&header, archive.size as usize)?.entry(index)?;
            let stored = disc
                .image
                .read(archive.offset + entry.offset as u64, entry.size as u64)?;
            spent[0] += start.elapsed();
            let start = Instant::now();
            let data = if entry.compressed {
                decompress(&stored)?
            } else {
                stored
            };
            spent[1] += start.elapsed();
            let start = Instant::now();
            let file = SceneFile::decode(&SourceFile::alone(&data))?;
            spent[2] += start.elapsed();
            let start = Instant::now();
            let shared = SceneFile::archive_shared_images(&data)?;
            spent[3] += start.elapsed();
            let check = |old: usize, new: usize| {
                assert!(
                    file.model.textures[old] == shared.model.textures[new],
                    "{id} texture {old}"
                );
            };
            assert_eq!(file.model.materials.len(), shared.model.materials.len());
            for (old, new) in file.model.materials.iter().zip(&shared.model.materials) {
                assert_eq!(old.layers.len(), new.layers.len());
                for (a, b) in old.layers.iter().zip(&new.layers) {
                    check(a.texture, b.texture);
                }
            }
            let images = |scene: &SceneFile| {
                scene
                    .pieces
                    .iter()
                    .flat_map(|p| &p.animations)
                    .flat_map(|a| &a.materials)
                    .flat_map(|m| &m.layers)
                    .flat_map(|layer| &layer.image.keys)
                    .map(|k| k.value as usize)
                    .collect::<Vec<_>>()
            };
            let old = images(&file);
            let new = images(&shared);
            assert_eq!(old.len(), new.len());
            for (a, b) in old.into_iter().zip(new) {
                check(a, b);
            }
            bytes[0] += archive.size;
            bytes[1] += (header.len() + entry.size) as u64;
            bytes[2] += data.len() as u64;
            bytes[3] += file
                .model
                .textures
                .iter()
                .map(|t| t.pixels.len() as u64)
                .sum::<u64>();
            bytes[4] += shared
                .model
                .textures
                .iter()
                .map(|t| t.pixels.len() as u64)
                .sum::<u64>();
        }
        assert!(!files.is_empty() && bytes[1] < bytes[0] && bytes[4] < bytes[3]);
        println!(
            "{} fighter models: bytes [whole, selected, expanded, RGBA, shared] {bytes:?}; host [read, expand, decode, shared] {spent:?}",
            files.len()
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn held_shots_and_falling_shots_match_scripted_actions() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl0000")
            .context("Ninja Borg")?;
        choice.challenge = Some((0, 2));
        let seed = 1_420_640_971;
        let mut scripted = game.start_with_updates(choice, seed, false)?;
        let mut native = game.start(choice, seed)?;
        let mut actions = BTreeSet::new();
        for tick in 0..2200 {
            let command = crate::barrage_command(tick);
            scripted.tick(command)?;
            native.tick(command)?;
            let mut starts = false;
            for (_, fighter) in native.battle.units() {
                let state = fighter.state();
                let layer = state.upper.as_ref().unwrap_or(&state.body);
                if fighter.profile().id.as_str() == "pl0000" && layer.action.starts_with("planned_") {
                    actions.insert(layer.action.clone());
                    starts |= layer.ticks <= 1;
                }
            }
            if starts || tick % 30 == 29 || tick == 2199 {
                assert_eq!(
                    native.battle.digest(),
                    scripted.battle.digest(),
                    "Shot tick {}",
                    tick + 1
                );
            }
        }
        for expected in ["planned_shot", "planned_falling_shot"] {
            assert!(actions.contains(expected), "Missing {expected}: {actions:?}");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn four_fighter_course_matches_scripted_movement() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        choice.challenge = Some((0, 3));
        // At tick 5400 a fighter has almost stopped. Rhai keeps its facing
        // even though a tiny positive speed remains after braking.
        let seed = 1_699_411_726;
        let mut scripted = game.start_with_updates(choice, seed, false)?;
        let mut native = game.start(choice, seed)?;
        for tick in 0..6400 {
            let command = crate::barrage_command(tick);
            scripted.tick(command)?;
            native.tick(command)?;
            if tick % 60 == 59 || native.battle.outcome().is_some() {
                assert_eq!(
                    scripted.battle.digest(),
                    native.battle.digest(),
                    "tick {}",
                    tick + 1
                );
            }
            if native.battle.outcome().is_some() {
                break;
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn repeated_reserves_reuse_only_their_commanders_constants() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        for (round, seed) in [(0, 61_294_269), (1, 170_903_757)] {
            choice.challenge = Some((0, round));
            let mut native = game.start(choice, seed)?;
            let mut reference = game.start_with_updates(choice, seed, false)?;
            let total = native.battle.reserves_in_order().count();
            let distinct = native
                .battle
                .units()
                .map(|(id, unit)| {
                    let opening = &unit.profile().id;
                    native
                        .battle
                        .waiting(id)
                        .map(|s| &s.profile.id)
                        .filter(|p| *p != opening)
                        .collect::<BTreeSet<_>>()
                        .len()
                })
                .sum::<usize>();
            assert!(distinct < total);
            assert!(native.battle.prepare_reserves(distinct - 1) < total);
            assert_eq!(native.battle.prepare_reserves(distinct), total);
            let mut arrivals = 0;
            for tick in 0..8000 {
                let command = crate::barrage_command(tick);
                reference.tick(command)?;
                native.tick(command)?;
                let arrived = native
                    .battle
                    .events()
                    .iter()
                    .filter(|e| matches!(e, capsule_simulation::battle::BattleEvent::Arrived { .. }))
                    .count();
                arrivals += arrived;
                if arrived > 0 || tick % 60 == 59 || native.battle.outcome().is_some() {
                    assert_eq!(
                        native.battle.digest(),
                        reference.battle.digest(),
                        "seed {seed} tick {}",
                        tick + 1
                    );
                }
                if native.battle.outcome().is_some() {
                    break;
                }
            }
            assert!(arrivals > 9, "seed {seed} reached {arrivals} replacements");
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn replacement_fighters_are_ready_before_play() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut choice = game.defaults();
        choice.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl0102")
            .context("Gatling")?;
        choice.challenge = Some((1, 5));
        let mut scene = game.start(choice, 105)?;
        assert_eq!(scene.battle.units().count(), 4);
        let mut arrivals = 0;
        for tick in 0..1800 {
            scene.tick(crate::barrage_command(tick))?;
            for event in scene.battle.events() {
                if let capsule_simulation::battle::BattleEvent::Arrived { unit } = event {
                    let fighter = scene.battle.unit(*unit).context("Missing replacement")?;
                    let key = appearance(fighter).context("Missing appearance")?;
                    assert!(
                        scene.models.contains_key(key) || scene.reserve_models.iter().any(|r| &r.key == key),
                        "Unscheduled replacement at {tick}: {key:?}"
                    );
                    arrivals += 1;
                }
            }
        }
        assert!(arrivals >= 2);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn all_courses_draw_valid_squads_and_starts() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = Game::load(crate::paths(disc.into(), content), Path::new(&cache))?;
        for (course, len) in [5, 10, 15].into_iter().enumerate() {
            assert_eq!(game.rounds(course)?, len);
            for round in 0..len {
                let mut choice = game.defaults();
                choice.reserves = [Some(1), Some(2)];
                choice.challenge = Some((course, round));
                let mut plan = game.plan(choice);
                game.challenge(&mut plan, course, round, 100 + round as u64)?;
                let music = plan.music.context("No Challenge music")?;
                if round + 1 == len {
                    assert_eq!(music, game.music_at("final_music", 0)?);
                } else if (round + 1) % 5 == 0 {
                    assert!(matches!(music, 13 | 14));
                } else {
                    assert!(matches!(music, 6 | 7 | 9..=12));
                }
                assert_eq!(plan.teams[0].commanders[0].squad.len(), 3);
                assert!(!plan.teams[1].commanders.is_empty());
                assert!(plan.borgs().all(|id| game.index.entries.contains_key(id)));
                if round == 0 || round + 1 == len {
                    let mut scene = game.start(choice, 100 + round as u64)?;
                    scene.tick(UnitCommand::default())?;
                    assert!(scene.player().is_some());
                }
            }
        }
        Ok(())
    }
}
