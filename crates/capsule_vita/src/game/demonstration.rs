//! The unattended title battle. The draws for its squads and camera
//! never consume the campaign's RNG or change a player's selection.
use super::*;
use capsule_simulation::roving::{RovingCamera, RovingScene};
use fastrand::Rng;
use serde::Deserialize;

#[derive(Deserialize)]
struct Rules {
    fighters: usize,
    borgs: usize,
    skill: u32,
    times: usize,
    absent_family: usize,
}

impl Game {
    pub(crate) fn demonstration(&self, seed: u64) -> Result<BattlePlan> {
        let mut rng = Rng::with_seed(seed);
        // Preserve the Vita's 32-bit table draws when replaying handheld
        // loader failures on a 64-bit host. This RNG is local to attract mode.
        let pick = |rng: &mut Rng, count: usize| rng.u32(0..count as u32) as usize;
        let rules: Rules =
            toml::Value::Table(self.table("demonstration_rules")?.values.clone()).try_into()?;
        let draw = |rng: &mut Rng, table: &str, key: &str| -> Result<u32> {
            let rows = &self.table(table)?.rows;
            ensure!(!rows.is_empty(), "Empty demo table");
            let row = &rows[pick(rng, rows.len())];
            Ok(u32::try_from(row[key].as_integer().context("Demo number")?)?)
        };
        let number = draw(&mut rng, "demonstration_stages", "stage")?;
        let (id, stage) = self
            .library
            .stages
            .iter()
            .find(|(_, s)| s.number == Some(number))
            .context("Demo stage")?;
        let mut plan = self.plan(self.defaults());
        plan.stage = stage
            .by_time
            .get(pick(&mut rng, rules.times))
            .unwrap_or(id)
            .clone();
        let lists = self.library.stages[&plan.stage].obstacles.len();
        plan.obstacles = pick(&mut rng, lists + 1).checked_sub(1);
        plan.teams = vec![TeamPlan::default(); 2];
        let listed = |name: &str| -> Result<BTreeSet<i64>> {
            self.table(name)?
                .rows
                .iter()
                .map(|r| r["borg"].as_integer().context("Demo borg"))
                .collect()
        };
        let excluded = listed("demonstration_absent")?;
        let rare = listed("demonstration_rare")?;
        let sizes = &self.table("borg_family_sizes")?.rows;
        let mut has_rare = false;
        let mut starts = [pick(&mut rng, 4), pick(&mut rng, 4)];
        for n in 0..rules.fighters {
            let side = n % 2;
            let mut squad = Vec::with_capacity(rules.borgs);
            // Draw the family first. Sampling uniformly from the roster would
            // disproportionately favour families with many variants.
            for _ in 0..1024 {
                let family = pick(&mut rng, sizes.len());
                let variants = sizes[family]["count"].as_integer().context("Demo family size")?;
                if variants <= 0 {
                    continue;
                }
                let borg = family as i64 * 256 + rng.i64(0..variants);
                if family == rules.absent_family
                    || excluded.contains(&borg)
                    || has_rare && rare.contains(&borg)
                {
                    continue;
                }
                let id: Id = format!("pl{borg:04x}").parse()?;
                // Generated form aliases have longer names, and are never
                // selected by a four-digit disc number.
                if !self.index.entries.contains_key(&id) {
                    continue;
                }
                has_rare |= rare.contains(&borg);
                squad.push(SquadMember {
                    borg: id,
                    colour: Some("normal".into()),
                    level: Some(0),
                    health: None,
                });
                if squad.len() == rules.borgs {
                    break;
                }
            }
            ensure!(squad.len() == rules.borgs, "Incomplete demo squad");
            let row = (number as usize * 2 + side) * 4 + starts[side] % 4;
            starts[side] += 1;
            let [x, z]: [f32; 2] = self.field("versus_starts", row, "place")?.clone().try_into()?;
            plan.teams[side].commanders.push(CommanderPlan {
                squad,
                repeats: true,
                skill: rules.skill,
                start: StartPlan {
                    place: Place::At([x, 0., z]),
                    keeps_to_stage: true,
                    ..Default::default()
                },
                ..Default::default()
            });
        }
        plan.music = Some(draw(&mut rng, "battle_musics", "music")?);
        Ok(plan)
    }
}

pub(crate) struct Audience {
    camera: RovingCamera,
    rng: Rng,
    size_share: f32,
    waiting: bool,
    pub fade_at: u64,
    pub fade: u32,
}
impl Audience {
    pub(crate) fn subject(&self) -> Option<UnitId> {
        self.camera.subject().map(UnitId::new)
    }

    pub fn start(scene: &mut Match, seed: u64, fade_at: u64, fade: u32) -> Result<()> {
        #[derive(Deserialize)]
        struct Lens {
            size_share: f32,
            roving: capsule_content::definition::RovingDefinition,
        }
        let lens: Lens = toml::from_str(include_str!(
            "../../../../content/definitions/cameras/follow.toml"
        ))?;
        scene.battle.set_played(false);
        scene.camera.eye = glam::Vec3::new(0., 900., 1600.);
        scene.camera.focus = glam::Vec3::Y * 100.;
        scene.audience = Some(Box::new(Self {
            camera: RovingCamera::new(lens.roving),
            rng: Rng::with_seed(seed),
            size_share: lens.size_share,
            waiting: true,
            fade_at,
            fade,
        }));
        scene.follow(true);
        Ok(())
    }
    pub(super) fn follow(&mut self, battle: &mut Battle, view: &mut camera::Follow) {
        if self.waiting && !battle.expects_units() {
            self.waiting = false;
            battle.set_played(true);
        }
        self.camera
            .advance(&RovingScene::of(battle, self.size_share), &mut self.rng);
        if let Some(look) = self.camera.look() {
            view.eye = look.eye;
            view.focus = look.focus;
        }
    }
}

// The measured title sequence spends 212 ticks on the versus screen,
// followed by 3436 battle ticks and the 60-tick fade.
#[cfg(any(test, not(target_os = "vita")))]
const FADE_AT: u64 = 3436;
#[cfg(any(test, not(target_os = "vita")))]
const FADE: u32 = 60;

/// Reproduce a handheld demo without display pacing, graphics or sound.
#[cfg(not(target_os = "vita"))]
pub(crate) fn benchmark(game: &Game) -> Result<()> {
    use capsule_simulation::battle::{BattleEvent, UnitThreads};
    let seed = std::env::var("CAPSULE_SEED")
        .ok()
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(42);
    let ticks = std::env::var("CAPSULE_TICKS")
        .ok()
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(FADE_AT + u64::from(FADE));
    ensure!(ticks > 0, "CAPSULE_TICKS must be positive");
    ensure!(parallel_available(), "Failed to start simulation worker");
    let phases = std::env::var_os("CAPSULE_PHASES").is_some();
    let plan = game.demonstration(seed)?;
    println!(
        "Demo {} seed={seed} workers={}",
        plan.stage,
        rayon::current_num_threads()
    );
    let mut expected = None;
    for (native, mode) in [
        (false, UnitThreads::One),
        (true, UnitThreads::One),
        (true, crate::parallel_mode()),
    ] {
        let progress = std::sync::atomic::AtomicUsize::new(0);
        let mut scene = game.deploy_while(plan.clone(), seed, native, Some(&progress), || true)?;
        scene.battle.set_threads(mode);
        Audience::start(&mut scene, seed, FADE_AT, FADE)?;
        let mut checks = Vec::new();
        for tick in 1..=ticks {
            let before = scene.timing;
            scene.tick(UnitCommand::default())?;
            if phases {
                println!("phase={tick} {}", scene.timing.since(before));
            }
            let arrival = scene
                .battle
                .events()
                .iter()
                .any(|event| matches!(event, BattleEvent::Arrived { .. }));
            let finished = tick == ticks || scene.battle.outcome().is_some();
            if tick % 120 == 0 || arrival || finished {
                checks.push((tick, scene.battle.digest(), scene.camera.eye, scene.camera.focus));
            }
            if finished {
                break;
            }
        }
        println!(
            "native={native} parallel={} {} digest={:x}",
            mode != UnitThreads::One,
            scene.timing,
            checks.last().unwrap().1
        );
        ensure!(
            expected.get_or_insert_with(|| checks.clone()) == &checks,
            "Demo battle or camera changed with rule evaluation or worker count"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn retail_demo_replays_keep_all_repeated_parts_in_the_snapshot() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let progress = std::sync::atomic::AtomicUsize::new(0);
        let mut frame = crate::pipeline::Frame::default();
        let mut history = Default::default();
        let mut repeated = false;
        for seed in [
            476594483, 660985806, 828088058, 999239165, 1169261812, 1335461214, 880452113, 1015821365,
            43018655, 434257001, 696739180, 966685827, 1100738883, 67643390, 77893205,
        ] {
            let plan = game.demonstration(seed)?;
            let mut reference = game.deploy_while(plan.clone(), seed, false, Some(&progress), || true)?;
            let mut scene = game.deploy_while(plan, seed, true, Some(&progress), || true)?;
            assert!(scene.reserve_models.len() <= 16);
            let cached = scene
                .reserve_models
                .iter()
                .filter_map(|m| m.archive.as_ref())
                .map(Vec::len)
                .sum::<usize>();
            assert!(cached > 0 && cached <= 2 << 20);
            Audience::start(&mut reference, seed, FADE_AT, FADE)?;
            Audience::start(&mut scene, seed, FADE_AT, FADE)?;
            let mut first = BTreeSet::new();
            let mut cold = BTreeSet::new();
            let last = FADE_AT + u64::from(FADE);
            for tick in 1..=last {
                reference.tick(UnitCommand::default())?;
                scene.tick(UnitCommand::default())?;
                frame.capture(&scene, &mut history);
                if seed == 696739180 && tick == 2774 && game.library.assets.disc().image.game_id() == "GG4P08"
                {
                    // This arrival was a cold read on the handheld with six
                    // reserves uploaded. It is the seventh distinct model.
                    let unit = scene.battle.unit(UnitId::new(2)).unwrap();
                    assert_eq!(unit.profile().id.as_str(), "pl0901");
                    assert_eq!(appearance(unit), Some(&scene.reserve_models[6].key));
                }
                if seed == 77893205 && tick == 2848 && game.library.assets.disc().image.game_id() == "GG4P08"
                {
                    // The second squad reached its third reserve with only
                    // eight uploads at 63 MiB. Its next model was a cold read.
                    let unit = scene.battle.unit(UnitId::new(1)).unwrap();
                    assert_eq!(unit.profile().id.as_str(), "pl080c");
                    assert_eq!(appearance(unit), Some(&scene.reserve_models[9].key));
                }
                // Cyber Girl Hyper hands an airborne shot from the upper
                // body to the whole body and back, then uses drones and melee.
                let hyper = seed == 67643390 && matches!(tick, 820..=865 | 1159..=1178 | 1383..=1435);
                if hyper || tick % 120 == 0 || tick == last || frame.arrivals != 0 {
                    assert_eq!(
                        reference.battle.digest(),
                        scene.battle.digest(),
                        "Demo {seed} tick {tick}"
                    );
                    assert_eq!(reference.camera.eye, scene.camera.eye);
                    assert_eq!(reference.camera.focus, scene.camera.focus);
                }
                let units = scene.battle.units().filter(|(_, u)| !u.state().is_gone);
                for ((_, unit), fighter) in units.zip(&frame.units) {
                    if let Some(key) = &fighter.appearance
                        && !scene.models.contains_key(key)
                        && !scene.reserve_models.iter().any(|r| &r.key == key)
                    {
                        cold.insert(unit.profile().id.clone());
                    }
                    let copies = unit.pose().pose.copies();
                    assert_eq!(copies, fighter.copies);
                    if !copies.is_empty() {
                        repeated = true;
                        first.insert((unit.profile().id.clone(), copies.len()));
                    }
                }
            }
            eprintln!("Demo {seed}: {} copies {first:?} cold {cold:?}", scene.timing);
        }
        assert!(repeated);
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn demo_reserves_have_identical_rigs_and_every_stage_deploys() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let progress = std::sync::atomic::AtomicUsize::new(0);
        let mut stages = BTreeSet::new();
        let mut checked = BTreeSet::new();
        for (seed, expected) in [(170076823, "st2b"), (309870443, "st0b"), (428150976, "st4c")] {
            let plan = game.demonstration(seed)?;
            assert_eq!(plan.stage.as_str(), expected);
            let scene = game.deploy_while(plan, seed, true, Some(&progress), || true)?;
            assert!(scene.models.len() <= 4);
        }
        for seed in std::iter::once(42).chain(0..400) {
            let plan = game.demonstration(seed)?;
            if !stages.insert(plan.stage.clone()) {
                continue;
            }
            for id in plan.borgs() {
                if !checked.insert(id.clone()) {
                    continue;
                }
                let borg = game.index.borg(id)?;
                let asset = &borg.appearances[&borg.default_colour];
                let full = game.library.model::<Model>(asset)?;
                let rig = SceneFile::archive_pieces(&game.library.assets.read(asset)?, &BTreeSet::new())?;
                assert_eq!(full.skeleton, rig.model.skeleton, "{id}");
                assert!(rig.model.meshes.is_empty() && rig.model.textures.is_empty());
            }
            let mut scene = game
                .deploy_while(plan.clone(), seed, true, Some(&progress), || true)
                .with_context(|| format!("Demo {} seed {seed}", plan.stage))?;
            assert!(scene.models.len() <= 4);
            if seed == 42 {
                let reference = game.deploy(plan.clone(), seed, true)?;
                assert_eq!(scene.battle.digest(), reference.battle.digest());
            }
            Audience::start(&mut scene, seed, 3436, 60)?;
            for _ in 0..60 {
                scene.tick(UnitCommand::default())?;
            }
            eprintln!(
                "Demo {} seed {seed}: {} appearances",
                plan.stage,
                scene.models.len()
            );
        }
        eprintln!("Demo: {} stages, {} rigs", stages.len(), checked.len());
        assert!(stages.len() >= 13 && checked.len() > 100);
        Ok(())
    }
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn demo_draws_repeating_squads_and_switches_camera() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut seen = BTreeSet::new();
        let mut stages = BTreeSet::new();
        let mut rare_count = 0;
        for seed in 0..128 {
            let plan = game.demonstration(seed)?;
            stages.insert(plan.stage.clone());
            let mut rare = 0;
            for team in &plan.teams {
                assert!(!team.has_energy);
                assert_eq!(team.commanders.len(), 2);
                assert_ne!(team.commanders[0].start, team.commanders[1].start);
                for c in &team.commanders {
                    assert!(!c.is_player && c.repeats && c.skill == 7 && c.squad.len() == 8);
                    for member in &c.squad {
                        let id = &member.borg;
                        let number = i64::from_str_radix(&id.as_str()[2..], 16)?;
                        let listed = |table| {
                            game.table(table)
                                .unwrap()
                                .rows
                                .iter()
                                .any(|row| row["borg"].as_integer() == Some(number))
                        };
                        assert!(number / 256 != 4 && !listed("demonstration_absent"));
                        rare += usize::from(listed("demonstration_rare"));
                        if seen.insert(id.clone()) {
                            let borg = game.index.borg(id)?;
                            assert!(
                                borg.form_of.is_none() && borg.appearances.contains_key("normal"),
                                "{id}"
                            );
                        }
                    }
                }
            }
            assert!(rare <= 1);
            rare_count += rare;
        }
        assert!(rare_count > 0 && stages.len() >= 13 && seen.len() > 100);
        let mut scene = game.deploy(game.demonstration(42)?, 42, true)?;
        Audience::start(&mut scene, 42, 3436, 60)?;
        assert!(scene.player().is_none());
        let mut eyes = BTreeSet::new();
        let mut subjects = BTreeSet::new();
        let mut locks = 0;
        let mut frame = crate::pipeline::Frame::default();
        let mut history = Default::default();
        for tick in 1..=3496 {
            scene.tick(UnitCommand::default())?;
            assert!(scene.camera.eye.is_finite() && scene.camera.focus.is_finite());
            assert!(scene.battle.outcome().is_none(), "Demo ended at {tick}");
            if tick % 300 == 0 {
                eyes.insert(scene.camera.eye.to_array().map(|v| v as i32));
            }
            if tick % 10 == 1 {
                frame.capture(&scene, &mut history);
                let sight = frame.sight.context("Missing attract sight line")?;
                if let Some(id) = scene.audience.as_ref().unwrap().subject() {
                    let unit = scene.battle.unit(id).context("Missing camera subject")?;
                    assert!(unit.is_fighting());
                    subjects.insert(id);
                    assert_eq!(sight.player, unit.target_point());
                    let enemy = unit
                        .state()
                        .target
                        .and_then(|t| t.as_unit())
                        .and_then(|id| scene.battle.unit(id))
                        .filter(|u| u.state().team != unit.state().team && u.is_fighting());
                    assert_eq!(sight.enemy, enemy.map(|u| u.target_point()));
                    locks += usize::from(sight.enemy.is_some());
                } else {
                    assert_eq!(sight.player, scene.camera.focus);
                    assert_eq!(sight.enemy, None);
                }
            }
        }
        assert!(subjects.len() > 1 && locks > 0);
        assert!(eyes.len() > 6 && !scene.audience.unwrap().waiting);
        Ok(())
    }
}
