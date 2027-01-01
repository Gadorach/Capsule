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
        ensure!(round < self.rounds(course)?, "Course finished");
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
        let musics = &self.table("battle_musics")?.rows;
        plan.music = musics
            .get(pick(musics.len()))
            .and_then(|r| r.get("music"))
            .and_then(toml::Value::as_integer)
            .map(|v| v as u32);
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
                    let profile = self.index.borg(&borg)?;
                    let cost = *profile.energy_cost.get("normal").context("Borg cost")? as usize * 2 / 3;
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
                        scene.models.contains_key(key) || scene.reserve_models.contains(key),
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
