use anyhow::{Context, Result, ensure};
use capsule_content::asset::AssetReference;
use capsule_content::definition::battle::{
    BattlePlan, CommanderPlan, Place, SquadMember, StartPlan, TeamPlan, WaveAct, WaveSource,
};
use capsule_content::definition::common::DefinitionId as Id;
use capsule_content::library::ContentLibrary;
#[cfg(not(target_os = "vita"))]
use capsule_content::library::ContentPaths;
use capsule_model::model::Model;
use capsule_model::scene::SceneFile;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleRules, Forces, Obstacle, draw_groups};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{AnimationFiles, UnitId, UnitProfile};
use glam::{Vec2, Vec3Swizzles};
#[cfg(not(target_os = "vita"))]
use std::path::Path;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
mod camera;
mod challenge;
#[cfg(any(target_os = "vita", feature = "preview"))]
mod opening;
#[cfg(any(target_os = "vita", feature = "preview"))]
pub use opening::Opening;
#[cfg(any(target_os = "vita", feature = "preview"))]
pub(crate) mod demonstration;
#[cfg(any(target_os = "vita", feature = "preview"))]
pub(crate) mod versus;

// Standalone CPU benchmark. Interactive builds use a separate pool in pipeline.rs.
#[cfg(not(target_os = "vita"))]
pub fn parallel_available() -> bool {
    static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let workers = std::env::var("CAPSULE_WORKERS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(2);
        if !(2..=3).contains(&workers) {
            return false;
        }
        match rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .use_current_thread()
            .stack_size(3 * 1024 * 1024)
            .start_handler(crate::diagnostics::simulation_cpu)
            .build_global()
        {
            Ok(()) => true,
            Err(error) => {
                checkpoint!("Simulation worker unavailable: {error}");
                false
            }
        }
    })
}

pub struct Game {
    pub library: Arc<ContentLibrary>,
    pub index: crate::cache::Index,
    pub roster: Vec<Id>,
    pub stages: Vec<Id>,
    pub missions: Vec<Id>,
    pub(crate) rules: Arc<BattleRules>,
}

#[derive(Clone, Copy, Default)]
pub struct Selection {
    pub player: usize,
    pub enemy: usize,
    pub stage: usize,
    pub mission: Option<usize>,
    pub skill: u32,
    pub reserves: [Option<usize>; 2],
    pub challenge: Option<(usize, usize)>,
}

pub struct ReserveModel {
    pub key: AssetReference,
    // Borrow the unpacked archive from rig loading until the graphics
    // thread can upload it. Only stock, unedited fighter files qualify.
    pub archive: Option<Vec<u8>>,
}

// A single resolved plan feeds both the briefing and the simulation.
// Keep terrain separate so the display can upload it before the loader
// starts building the fighters and their animation tables.
pub(crate) struct Deployment {
    pub plan: BattlePlan,
    pub battle: Battle,
    pub terrain: Option<Model>,
    props: BTreeMap<AssetReference, Model>,
    seed: u64,
    native: bool,
}

pub struct Match {
    // Room seats keep ownership even after their camera starts watching
    // another unit. Ordinary battles discover the sole player each tick.
    pub local_player: Option<UnitId>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub voice_seed: u64,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub commanders_speak: bool,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub audience: Option<Box<demonstration::Audience>>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub opening: Opening,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub seen: BTreeSet<(Id, String)>,
    // Slots can be reused by later waves. Remember every commander who entered.
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub commanders: BTreeSet<(usize, Id)>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub defeated: Vec<(Id, String)>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub partner: Option<usize>,
    pub timing: crate::diagnostics::Simulation,
    #[cfg(vita_debugger)]
    pub decisions: [u32; 5],
    pub music: Option<u32>,
    pub battle: Battle,
    pub models: BTreeMap<AssetReference, SceneFile>,
    pub reserve_models: Vec<ReserveModel>,
    pub props: BTreeMap<AssetReference, Model>,
    pub stage: Model,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub stage_id: Id,
    pub view: Heading,
    pub camera: camera::Follow,
}

impl Game {
    #[cfg(not(target_os = "vita"))]
    pub fn load(paths: ContentPaths, cache: &Path) -> Result<Self> {
        let (library, index) = crate::cache::load(paths, cache)?;
        Self::from_data(library, index)
    }

    #[cfg(not(target_os = "vita"))]
    pub fn from_data(library: ContentLibrary, index: crate::cache::Index) -> Result<Self> {
        let rules = Self::compile(&library)?;
        Self::assemble(library, index, rules)
    }

    pub fn compile(library: &ContentLibrary) -> Result<BattleRules> {
        checkpoint!("Compiling rules and AI scripts");
        let mut rules = BattleRules::compile(library, library.rules.keys().next().context("No rules")?)?;
        let optimized = rules.optimize_unit_updates();
        checkpoint!("Native unit updates={optimized}");
        Ok(rules)
    }

    pub fn assemble(library: ContentLibrary, index: crate::cache::Index, rules: BattleRules) -> Result<Self> {
        let roster: Vec<_> = index
            .entries
            .iter()
            .filter(|(_, b)| b.playable)
            .map(|(id, _)| id.clone())
            .collect();
        let stages: Vec<_> = library.stages.keys().cloned().collect();
        let missions = library
            .missions
            .iter()
            .filter(|(_, m)| m.battle.teams.len() >= 2 && !m.battle.teams[0].commanders.is_empty())
            .map(|(id, _)| id.clone())
            .collect();
        ensure!(roster.len() >= 2 && !stages.is_empty(), "No playable matches");
        Ok(Self {
            library: Arc::new(library),
            index,
            roster,
            stages,
            missions,
            rules: Arc::new(rules),
        })
    }

    pub fn defaults(&self) -> Selection {
        let find = |name| self.roster.iter().position(|id| id.as_str() == name).unwrap_or(0);
        Selection {
            player: find("pl0000"),
            enemy: find("pl0100"),
            skill: 6,
            ..Default::default()
        }
    }

    pub(crate) fn plan(&self, choice: Selection) -> BattlePlan {
        let member = |index: usize| SquadMember {
            borg: self.roster[index].clone(),
            colour: None,
            level: None,
            health: None,
        };
        let force = || {
            std::iter::once(choice.player)
                .chain(choice.reserves.into_iter().flatten())
                .map(member)
                .collect()
        };
        if let Some(index) = choice.mission {
            let mut plan = self.library.missions[&self.missions[index]].battle.clone();
            let leader = &mut plan.teams[0].commanders[0];
            leader.is_player = true;
            leader.squad = force();
            return plan;
        }
        let team = |is_player: bool, index| TeamPlan {
            has_energy: true,
            commanders: vec![CommanderPlan {
                is_player,
                skill: choice.skill,
                squad: if is_player { force() } else { vec![member(index)] },
                start: StartPlan {
                    place: Place::At([0., 0., if is_player { -550. } else { 550. }]),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        BattlePlan {
            mission: None,
            stage: self.stages[choice.stage].clone(),
            obstacles: None,
            rules: None,
            music: None,
            objective: None,
            commanders_speak: false,
            ending: Default::default(),
            wave_colours: vec![],
            teams: vec![team(true, choice.player), team(false, choice.enemy)],
        }
    }

    #[cfg(not(target_os = "vita"))]
    pub fn start(&self, choice: Selection, seed: u64) -> Result<Match> {
        self.start_with_updates(choice, seed, true)
    }

    #[cfg(not(target_os = "vita"))]
    pub(crate) fn start_with_updates(&self, choice: Selection, seed: u64, native: bool) -> Result<Match> {
        self.deploy(self.setup(choice, seed)?, seed, native)
    }

    pub(crate) fn setup(&self, choice: Selection, seed: u64) -> Result<BattlePlan> {
        let mut plan = self.plan(choice);
        if let Some((course, round)) = choice.challenge {
            self.challenge(&mut plan, course, round, seed)?;
        } else if choice.mission.is_none() {
            // Desktop GameSession::chosen_music uses the full seed and
            // does not take a draw from the deployment RNG.
            let tracks = self.table("battle_musics")?.rows.len();
            let index = seed.checked_rem(tracks as u64).context("Missing battle music")?;
            plan.music = Some(self.music_at("battle_musics", index as usize)?);
        }
        Ok(plan)
    }

    fn music_at(&self, list: &str, index: usize) -> Result<u32> {
        Ok(u32::try_from(
            self.field(list, index, "music")?
                .as_integer()
                .context("Battle track")?,
        )?)
    }

    pub(crate) fn deploy(&self, plan: BattlePlan, seed: u64, native: bool) -> Result<Match> {
        self.deploy_while(plan, seed, native, None, || true)
    }

    pub(crate) fn deploy_while(
        &self,
        plan: BattlePlan,
        seed: u64,
        native: bool,
        demo_progress: Option<&std::sync::atomic::AtomicUsize>,
        running: impl Fn() -> bool,
    ) -> Result<Match> {
        let (start, ()) = self.begin_deployment(plan, seed, native, &running, |_, _| ())?;
        self.deploy_fighters(start, demo_progress, running)
    }

    pub(crate) fn begin_deployment<T>(
        &self,
        mut plan: BattlePlan,
        seed: u64,
        native: bool,
        running: impl Fn() -> bool,
        on_plan: impl FnOnce(&BattlePlan, usize) -> T,
    ) -> Result<(Deployment, T)> {
        let lib = &self.library;
        draw_groups(&mut plan, &lib.groups, seed as usize);
        let stage = &lib.stages[&plan.stage];
        checkpoint!(
            "Loading stage {}, seed {seed}, mission {:?}",
            plan.stage,
            plan.mission
        );
        let rules = if native && plan.rules.is_none() {
            self.rules.clone()
        } else {
            let id = plan
                .rules
                .as_ref()
                .or_else(|| lib.rules.keys().next())
                .context("No rules")?;
            let mut rules = BattleRules::compile(lib, id)?;
            if native {
                rules.optimize_unit_updates();
            }
            Arc::new(rules)
        };
        // The roster and admission limit are now final. A display can
        // begin decoding its miniatures in parallel with the stage.
        let pending = on_plan(&plan, rules.definition().force.most_units);
        let mut scenery = None;
        if stage.decor.iter().any(|d| !d.strikable.is_empty()) && stock_model(lib, &stage.model)? {
            scenery = Some(terrain_model(lib, &stage.model, &stage.pieces)?);
        }
        let arena = Arena::load_with_model(&lib.assets, stage, rules.definition().into(), scenery.as_ref())?;
        let mut battle = Battle::new(rules, arena);
        let mut props = BTreeMap::new();
        if let Some(list) = plan.obstacles {
            let obstacles = Obstacle::of_list(lib, &plan.stage, list)?;
            let mut pieces: BTreeMap<_, Vec<usize>> = BTreeMap::new();
            for obstacle in &obstacles {
                let def = obstacle.definition();
                let parts = pieces.entry(&def.scene).or_default();
                parts.push(def.piece);
                parts.extend(def.base);
            }
            for (scene, mut selected) in pieces {
                ensure!(running(), "Battle load cancelled");
                selected.sort_unstable();
                selected.dedup();
                props.insert(scene.clone(), terrain_model(lib, scene, &selected)?);
            }
            battle.place_obstacles(obstacles);
            if let Some(turns) = &stage.obstacle_turns {
                battle.turn_obstacles(turns.clone());
            }
        }
        Ok((
            Deployment {
                plan,
                battle,
                terrain: scenery,
                props,
                seed,
                native,
            },
            pending,
        ))
    }

    pub(crate) fn deploy_fighters(
        &self,
        start: Deployment,
        demo_progress: Option<&std::sync::atomic::AtomicUsize>,
        running: impl Fn() -> bool,
    ) -> Result<Match> {
        let Deployment {
            plan,
            mut battle,
            terrain: scenery,
            props,
            seed,
            native,
        } = start;
        let lib = &self.library;
        let stage = &lib.stages[&plan.stage];
        #[cfg(any(target_os = "vita", feature = "preview"))]
        let stage_id = plan.stage.clone();
        let mut loaded = BTreeSet::new();
        let opening: BTreeSet<_> = plan
            .teams
            .iter()
            .flat_map(|t| &t.commanders)
            .filter_map(|c| c.squad.first().map(|b| &b.borg))
            .collect();
        // Challenge has three CPU squads. Upload their reserves one at a
        // time after transferring the opening roster to graphics memory.
        let squads = plan.mission.is_none()
            && plan
                .teams
                .iter()
                .filter(|team| team.commanders.len() >= 2)
                .count()
                >= 2;
        let demo = demo_progress.is_some();
        // The rig and the appearance live in the same PZZ member. Cache
        // its bytes, not the expanded textures, for the first replacements.
        let mut archives = BTreeMap::new();
        let mut archive_budget = if demo { 2 << 20 } else { 4 << 20 };
        let upcoming: BTreeSet<_> = plan
            .teams
            .iter()
            .flat_map(|team| &team.commanders)
            .flat_map(|c| c.squad.iter().skip(1).take(if demo { 4 } else { 16 }))
            .map(|member| &member.borg)
            .collect();
        // Decoding a default appearance already pays for the mesh and texture
        // data to get its skeleton. Keep a bounded set for the first waves.
        let mut prepared: BTreeMap<AssetReference, SceneFile> = BTreeMap::new();
        let mut texture_bytes = 0usize;
        let mut wave_models = Vec::new();
        let waves: BTreeSet<_> = plan
            .teams
            .iter()
            .flat_map(|t| t.waves.iter().flatten())
            .filter_map(|step| match &step.act {
                WaveAct::Send(unit) => match &unit.source {
                    WaveSource::Borg(id) => Some(id),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        checkpoint!("Loading fighter profiles");
        let mut animations = AnimationFiles::new(&lib.assets);
        let fallback = battle.rules().definition().force.last_resort.clone();
        let fallback = fallback
            .iter()
            .filter(|_| plan.teams.iter().any(|t| t.outlives_squads));
        let mut profiles = Vec::new();
        for (position, id) in plan.borgs().chain(fallback).enumerate() {
            let entry = self.index.entries.get(id).context("Missing borg")?;
            for form in &entry.forms {
                if loaded.insert(form) {
                    profiles.push((position, id, form));
                }
            }
        }
        let profile_count = profiles.len();
        drop(loaded);
        // Read one definition ahead of the rig/animation work. A rendezvous
        // channel bounds this to a single extra profile. The consumer alone
        // installs profiles, in plan order, with the same animation cache.
        std::thread::scope(|scope| -> Result<()> {
            let (tx, rx) = std::sync::mpsc::sync_channel(0);
            let order = &profiles;
            let index = &self.index;
            let prefetch = native && !demo && profile_count >= 4 && room_to_prepare();
            if prefetch {
                std::thread::Builder::new()
                    .stack_size(2 << 20)
                    .spawn_scoped(scope, move || {
                        for &(_, _, form) in order {
                            if !room_to_prepare() || tx.send(index.borg(form)).is_err() {
                                break;
                            }
                        }
                    })
                    .ok();
            } else {
                drop(tx);
            }
            for &(position, id, form) in order {
                if let Some(progress) = demo_progress {
                    progress.store(position, std::sync::atomic::Ordering::Relaxed);
                }
                ensure!(running(), "Battle load cancelled");
                check_memory()?;
                // A low heap or unavailable worker leaves the rest serial.
                let borg = rx.recv().unwrap_or_else(|_| self.index.borg(form))?;
                let asset = borg.appearances.get(&borg.default_colour).context("No model")?;
                if form == id && waves.contains(id) {
                    // Frequent wave colours are chosen on arrival. Prepare
                    // their art without asking the battle RNG for the result.
                    for colour in plan
                        .wave_colours
                        .iter()
                        .filter(|d| d.one_in <= 4)
                        .flat_map(|d| &d.colours)
                    {
                        if let Some(key) = borg.appearances.get(colour)
                            && key != asset
                            && !wave_models.contains(key)
                        {
                            wave_models.push(key.clone());
                        }
                    }
                }
                let skeleton = if let Some(scene) = prepared.get(asset) {
                    scene.model.skeleton.clone()
                } else if (demo || squads) && !opening.contains(form) && lib.assets.edits(asset)?.is_empty() {
                    // Decode only the rig for reserves and forms.
                    let data = lib.assets.read(asset)?;
                    let skeleton = SceneFile::archive_pieces(&data, &BTreeSet::new())
                        .with_context(|| format!("Reserve skeleton {form}"))?
                        .model
                        .skeleton;
                    if upcoming.contains(form)
                        && data.len() <= archive_budget
                        && room_to_prepare()
                        && stock_fighter(lib, asset)?
                    {
                        archive_budget -= data.len();
                        archives.insert(asset.clone(), data);
                    }
                    skeleton
                } else if form == id && prepared.len() < 6 && room_to_prepare() {
                    let scene = fighter_scene(lib, asset)?;
                    let skeleton = scene.model.skeleton.clone();
                    let size = scene.model.textures.iter().map(|t| t.pixels.len()).sum::<usize>();
                    if texture_bytes + size <= 8 * 1024 * 1024 {
                        prepared.insert(asset.clone(), scene);
                        texture_bytes += size;
                    }
                    skeleton
                } else {
                    fighter_model(lib, asset)?.skeleton
                };
                let profile = UnitProfile::load(&mut animations, form.clone(), borg, skeleton)
                    .with_context(|| format!("Fighter profile {form}"))?;
                battle.add_profiles([Arc::new(profile)]);
            }
            Ok(())
        })?;
        drop(profiles);
        drop(animations);
        drop(opening);
        drop(upcoming);
        drop(waves);
        ensure!(running(), "Battle load cancelled");
        check_memory()?;
        let mind = lib.minds.keys().next().context("No computer opponent")?.clone();
        let music = plan.music;
        checkpoint!("Deploying battle ({profile_count} profiles)");
        #[cfg(any(target_os = "vita", feature = "preview"))]
        let partner = plan
            .teams
            .first()
            .and_then(|team| team.commanders.get(1))
            .and_then(|c| c.commander.as_ref())
            .and_then(|id| lib.commanders.get(id))
            .and_then(|c| c.number)
            .and_then(|n| usize::try_from(n).ok());
        #[cfg(any(target_os = "vita", feature = "preview"))]
        let commanders_speak = plan.commanders_speak;
        battle.deploy(Forces { plan, mind, seed })?;
        if native {
            let prepare_reserves = room_to_prepare();
            if prepare_reserves {
                let ready = battle.prepare_wave_units(6);
                checkpoint!("Prepared private script values for {ready} wave arrivals");
                if squads {
                    let count = battle.prepare_reserves(if demo { 4 } else { 16 });
                    checkpoint!("Prepared private script values for {count} replacements");
                }
            }
            // A large demo roster can leave less than the reserve budget.
            // Mind setup only needs the four opening fighters and shares
            // their existing tables. Keep headroom for the upload and audio.
            if prepare_reserves || (demo && room_for_opening_minds()) {
                let minds = battle.prepare_opening_minds();
                checkpoint!("Prepared {minds} opening AI minds");
                check_memory()?;
            }
        }
        let scene = match scenery {
            Some(scene) => scene,
            None => terrain_model(lib, &stage.model, &stage.pieces)?,
        };
        if !scene.meshes.is_empty() {
            checkpoint!(
                "Stage graphics: {} meshes, {} KiB, {} prop archives",
                scene.meshes.len(),
                scene.byte_count() / 1024,
                props.len()
            );
        }
        let mut game = Match {
            local_player: None,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            voice_seed: seed,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            commanders_speak,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            audience: None,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            opening: Opening::Playing(0),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            commanders: battle
                .units()
                .filter_map(|(_, u)| Some((u.spawn().team, u.spawn().commander.clone()?)))
                .collect(),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            seen: battle
                .units()
                .map(|(_, u)| (u.profile().base_id().clone(), u.spawn().colour.clone()))
                .collect(),
            #[cfg(any(target_os = "vita", feature = "preview"))]
            defeated: vec![],
            #[cfg(any(target_os = "vita", feature = "preview"))]
            partner,
            timing: Default::default(),
            #[cfg(vita_debugger)]
            decisions: [0; 5],
            music,
            battle,
            models: prepared,
            reserve_models: Vec::new(),
            props,
            stage: scene,
            #[cfg(any(target_os = "vita", feature = "preview"))]
            stage_id,
            view: Heading::default(),
            camera: Default::default(),
        };
        game.load_fighters(lib)?;
        // Modes often use the same archive as the base fighter. Queue only
        // distinct appearances, with the opening fighters' forms first.
        // Keep the handheld's existing upload and texture limits.
        let mut schedule = |asset: &AssetReference| {
            if game.reserve_models.len() < 16
                && !game.models.contains_key(asset)
                && !game.reserve_models.iter().any(|model| &model.key == asset)
            {
                game.reserve_models.push(ReserveModel {
                    key: asset.clone(),
                    archive: archives.remove(asset),
                });
            }
        };
        let starters = game.battle.units().map(|(_, unit)| (unit.spawn(), false));
        let reserves = game
            .battle
            .reserves_in_order()
            .take(if demo { 16 } else { usize::MAX })
            .map(|spawn| (spawn, true));
        for (spawn, reserve) in starters.chain(reserves) {
            let forms = game.battle.fighter_forms(&spawn.profile);
            if reserve
                && (squads || !forms.is_empty())
                && let Some(asset) = spawn_appearance(spawn)
            {
                schedule(asset);
            }
            for profile in forms {
                if !Arc::ptr_eq(&profile, &spawn.profile)
                    && let Some(asset) = profile_appearance(&profile, &spawn.colour)
                {
                    schedule(asset);
                }
            }
        }
        drop(archives);
        // Give the actual opening roster priority. Spend only the remaining
        // six-appearance / 8 MiB texture budget on optional wave variants.
        if !wave_models.is_empty() {
            let mut bytes = game
                .models
                .values()
                .flat_map(|s| &s.model.textures)
                .map(|t| t.pixels.len())
                .sum::<usize>();
            let before = game.models.len();
            for asset in wave_models {
                if game.models.len() >= 6 || bytes >= 8 * 1024 * 1024 || !room_to_prepare() {
                    break;
                }
                if game.models.contains_key(&asset) {
                    continue;
                }
                let Ok(file) = fighter_scene(lib, &asset) else {
                    continue;
                };
                let size = file.model.textures.iter().map(|t| t.pixels.len()).sum::<usize>();
                if bytes + size <= 8 * 1024 * 1024 {
                    game.models.insert(asset, file);
                    bytes += size;
                }
            }
            checkpoint!("Prepared {} additional wave colours", game.models.len() - before);
        }
        let bytes: usize = game
            .models
            .values()
            .flat_map(|s| &s.model.textures)
            .map(|t| t.pixels.len())
            .sum();
        checkpoint!(
            "Battle loaded; {} prepared appearances, {} KiB of textures",
            game.models.len(),
            bytes / 1024
        );
        game.follow(true);
        Ok(game)
    }
}

fn room_to_prepare() -> bool {
    #[cfg(target_os = "vita")]
    return crate::diagnostics::heap_mb() >= 80;
    #[cfg(not(target_os = "vita"))]
    true
}

fn room_for_opening_minds() -> bool {
    #[cfg(target_os = "vita")]
    return crate::diagnostics::heap_mb() >= 64;
    #[cfg(not(target_os = "vita"))]
    true
}

pub fn check_memory() -> Result<()> {
    #[cfg(target_os = "vita")]
    {
        unsafe extern "C" {
            fn heap_remaining() -> u32;
        }
        ensure!(
            unsafe { heap_remaining() } >= 32 * 1024 * 1024,
            "Low memory. Choose a smaller battle or a different fighter."
        );
    }
    Ok(())
}

// The stock PZZs often have many descriptors for the same texture. Keep
// original texture indices whenever edits or replacements can address them.
fn stock_fighter(lib: &ContentLibrary, asset: &AssetReference) -> Result<bool> {
    let name = asset.file.as_str();
    Ok(asset.entry.is_some() && name.starts_with("pl") && name.ends_with(".pzz") && stock_model(lib, asset)?)
}

pub(crate) fn stock_model(lib: &ContentLibrary, asset: &AssetReference) -> Result<bool> {
    Ok(asset.dye.is_none()
        && lib.assets.is_only_on_disc(&asset.file)
        && lib.assets.edits(asset)?.is_empty()
        && !lib.repaints.values().any(|r| r.scene.is_file_of(asset)))
}

pub(crate) fn terrain_model(
    lib: &ContentLibrary,
    asset: &AssetReference,
    selected: &[usize],
) -> Result<Model> {
    if stock_model(lib, asset)? {
        let data = lib.assets.read(asset)?;
        return if selected.is_empty() {
            Model::archive_shared_images(&data)
        } else {
            Model::archive_surfaces(&data, selected)
        }
        .with_context(|| format!("Loading scenery {asset}"));
    }
    let mut model = lib.model::<Model>(asset)?;
    model
        .meshes
        .retain(|m| selected.is_empty() || selected.contains(&m.part));
    Ok(model)
}

pub fn fighter_scene(lib: &ContentLibrary, asset: &AssetReference) -> Result<SceneFile> {
    if stock_fighter(lib, asset)? {
        return SceneFile::archive_shared_images(&lib.assets.read(asset)?)
            .with_context(|| format!("Loading {asset}"));
    }
    Ok(lib.model(asset)?)
}

pub fn fighter_model(lib: &ContentLibrary, asset: &AssetReference) -> Result<Model> {
    if stock_fighter(lib, asset)? {
        return Model::archive_shared_images(&lib.assets.read(asset)?)
            .with_context(|| format!("Loading {asset}"));
    }
    Ok(lib.model(asset)?)
}

// A fighter's private effects are pieces of its appearance. Use the same
// archive entry for the body and the shots, including alternate colours.
pub fn appearance(unit: &capsule_simulation::battle::BattleUnit) -> Option<&AssetReference> {
    spawn_appearance(unit.spawn())
}

fn spawn_appearance(spawn: &capsule_simulation::battle::UnitSpawn) -> Option<&AssetReference> {
    profile_appearance(&spawn.profile, &spawn.colour)
}

fn profile_appearance<'a>(profile: &'a UnitProfile, colour: &str) -> Option<&'a AssetReference> {
    let borg = &profile.borg;
    borg.appearances
        .get(colour)
        .or_else(|| borg.appearances.get(&borg.default_colour))
}

impl Match {
    fn load_fighters(&mut self, lib: &ContentLibrary) -> Result<()> {
        for (_, unit) in self.battle.units().filter(|(_, u)| !u.state().is_gone) {
            let asset = appearance(unit).context("No model")?;
            if self.models.contains_key(asset) {
                continue;
            }
            check_memory()?;
            self.models.insert(asset.clone(), fighter_scene(lib, asset)?);
        }
        Ok(())
    }

    /// The host checker only keeps the currently visible fighters.
    #[cfg(not(target_os = "vita"))]
    pub fn load_visible(&mut self, lib: &ContentLibrary) -> Result<()> {
        self.models.retain(|id, _| {
            self.battle
                .units()
                .any(|(_, u)| !u.state().is_gone && appearance(u) == Some(id))
        });
        self.load_fighters(lib)?;
        for shot in self.battle.projectiles() {
            let Some(def) = shot.definition() else { continue };
            let pieces = def.pieces().filter_map(|p| p.scene.as_ref());
            for asset in def.model.iter().chain(pieces) {
                if !self.props.contains_key(asset) {
                    check_memory()?;
                    self.props.insert(asset.clone(), lib.model(asset)?);
                }
            }
        }
        Ok(())
    }

    pub fn player(&self) -> Option<UnitId> {
        if let Some(id) = self.local_player {
            return self.battle.unit(id).filter(|u| !u.state().is_gone).map(|_| id);
        }
        self.battle
            .units()
            .find(|(_, u)| !u.state().is_gone && u.spawn().mind.is_none())
            .map(|(id, _)| id)
    }

    fn follow(&mut self, snap: bool) {
        #[cfg(any(target_os = "vita", feature = "preview"))]
        if let Some(audience) = &mut self.audience {
            audience.follow(&mut self.battle, &mut self.camera);
            return;
        }
        let Some(id) = self.player() else { return };
        let unit = self.battle.unit(id).unwrap();
        let origin = unit.target_point();
        let target = self.battle.place_aimed_at(id).or_else(|| {
            self.battle
                .units()
                .find(|(_, u)| !u.state().is_gone && u.state().team != unit.state().team)
                .map(|(_, u)| u.target_point())
        });
        if let Some(point) = target {
            let direction = (point - origin).xz();
            if direction.length_squared() > 1. {
                let heading = Heading::of(direction);
                self.view = if snap {
                    heading
                } else {
                    self.view.approached(heading, 9.)
                };
            }
        }
        let borg = &unit.profile().borg;
        let distance = (borg.body.height * unit.state().size * 3.5).clamp(350., 1400.);
        self.camera
            .follow(origin, target, self.view, distance, &borg.camera, snap);
    }

    pub(crate) fn advance_units(&mut self, commands: impl Fn(UnitId) -> UnitCommand) -> Result<()> {
        let mut last = crate::diagnostics::micros();
        #[cfg(vita_debugger)]
        let jobs = crate::diagnostics::Decisions::default();
        #[cfg(vita_debugger)]
        let tick = self.timing.ticks + 1;
        self.battle.advance_with_contacts(
            commands,
            |phase, _shots| {
                let now = crate::diagnostics::micros();
                let elapsed = now.saturating_sub(last);
                #[cfg(vita_debugger)]
                if matches!(phase, capsule_simulation::battle::BattlePhase::Think) {
                    self.decisions = jobs.summary(last, now);
                }
                self.timing.record(phase, elapsed);
                #[cfg(vita_debugger)]
                if matches!(phase, capsule_simulation::battle::BattlePhase::Projectiles) && elapsed >= 3000 {
                    crate::remote::volley(last, tick, elapsed, _shots);
                    last = crate::diagnostics::micros();
                    return;
                }
                last = now;
            },
            |_entering| {
                #[cfg(vita_debugger)]
                jobs.mark(_entering);
            },
            || {
                #[cfg(vita_debugger)]
                return crate::diagnostics::micros();
            },
            |_start, _id, _unit| {
                #[cfg(vita_debugger)]
                crate::remote::movement(_start, tick, _id, _unit);
            },
            #[cfg(vita_debugger)]
            (
                |shot, victim| (crate::diagnostics::micros(), shot.position, victim.state().health),
                |start, shot, victim, hit| {
                    crate::remote::contact(&crate::diagnostics::volley::Contact::measure(
                        start, tick, shot, victim, hit,
                    ));
                },
            ),
            #[cfg(not(vita_debugger))]
            (|_, _| (), |_, _, _, _| {}),
        )?;
        self.timing.ticks += 1;
        Ok(())
    }

    pub fn tick(&mut self, mut command: UnitCommand) -> Result<()> {
        #[cfg(any(target_os = "vita", feature = "preview"))]
        self.opening.before_actors(&mut self.battle, self.timing.ticks);
        command.view = self.view;
        let player = self.player();
        self.advance_units(|id| {
            if Some(id) == player {
                command
            } else {
                UnitCommand::default()
            }
        })?;
        #[cfg(any(target_os = "vita", feature = "preview"))]
        for event in self.battle.events() {
            use capsule_simulation::battle::BattleEvent;
            if let BattleEvent::Arrived { unit } | BattleEvent::Fused { unit } = event
                && let Some(u) = self.battle.unit(*unit)
            {
                self.seen
                    .insert((u.profile().base_id().clone(), u.spawn().colour.clone()));
                if let Some(commander) = &u.spawn().commander {
                    self.commanders.insert((u.spawn().team, commander.clone()));
                }
            }
            if let BattleEvent::Defeated {
                unit, by: Some(by), ..
            } = event
                && Some(*by) == player
                && let Some(other) = self.battle.unit(*unit)
                && other.state().team != 0
            {
                let first = other.first_borg();
                if first.borg.as_str() == "pl0503" {
                    for borg in ["pl0505", "pl0506"] {
                        self.defeated.push((borg.parse()?, first.colour.clone()));
                    }
                } else {
                    self.defeated.push((first.borg.clone(), first.colour.clone()));
                }
            }
        }
        self.follow(false);
        Ok(())
    }
}

pub fn stick(x: u8, y: u8) -> Vec2 {
    let raw = Vec2::new(x as f32 - 127.5, 127.5 - y as f32);
    raw.normalize_or_zero() * ((raw.length() - 20.) / 107.5).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn victory_king_and_fusion_models_are_ready_before_a_reserve_enters() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut plan = game.plan(game.defaults());
        let team = &mut plan.teams[0];
        let mut second = team.commanders[0].clone();
        second.is_player = false;
        second.squad[0].borg = "pl0601".parse()?;
        team.commanders.push(second);
        let squad = &mut team.commanders[0].squad;
        squad[0].borg = "pl0600".parse()?;
        let mut reserve = squad[0].clone();
        reserve.borg = "pl0610".parse()?;
        squad.push(reserve);
        let scene = game.deploy(plan, 42, true)?;
        let unit = scene.battle.unit(UnitId::new(0)).context("No leader")?;
        let fusion = unit.profile().borg.fusion.as_ref().context("Missing fusion")?;
        let result = &fusion.with[&"pl0601".parse::<Id>()?];
        for id in [
            "pl0610",
            "pl0610_as_pl0611",
            "pl0610_as_pl0612",
            result.into.as_str(),
            result.rider.as_str(),
        ] {
            let profile = unit
                .prepared_forms()
                .find(|p| p.id.as_str() == id)
                .context("Unprepared form")?;
            let asset = profile_appearance(profile, &unit.spawn().colour).context("No appearance")?;
            assert!(
                scene.models.contains_key(asset) || scene.reserve_models.iter().any(|m| &m.key == asset),
                "{id}"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn g_black_guard_flash_stays_at_the_shield_while_the_ray_grows() -> Result<()> {
        use capsule_content::definition::battle::Facing;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut plan = game.setup(game.defaults(), 42)?;
        // Place G RED behind the knight after the first shot pushes it back.
        // The disc marks the held special as piercing. Moving the impact
        // effect to the shield must not change who the shot can strike.
        let extra = plan.teams[1].commanders[0].clone();
        plan.teams[1].commanders.push(extra);
        for (i, c) in plan
            .teams
            .iter_mut()
            .flat_map(|t| t.commanders.iter_mut())
            .enumerate()
        {
            c.squad[0].borg = ["pl062a", "pl020a", "pl0000"][i].parse()?;
            c.start.place = Place::At([[0., 0., -300.], [0., 0., 300.], [-90., 0., 4400.]][i]);
            c.start.facing = Facing::Angle(if i == 0 { 0. } else { 180. });
            c.is_player = true;
            c.port = Some(i);
        }
        let mut scene = game.deploy(plan, 42, true)?;
        let mut blocked = 0;
        let mut behind = 0;
        for tick in 0..545 {
            let mut shield = None;
            let mut other = None;
            scene.battle.advance_with_contacts(
                |id| UnitCommand {
                    attack: id.index() == 0 && (120..250).contains(&tick),
                    special: id.index() == 0 && (320..475).contains(&tick),
                    ..Default::default()
                },
                |_, _| {},
                |_| {},
                || (),
                |_, _, _| {},
                (
                    |_, unit| unit.state().health,
                    |hp, shot, unit, hit| {
                        if shot.name != "special_charged" {
                            return;
                        }
                        assert!(hit.strike.pierces);
                        if hit.is_shielded {
                            shield = Some(shot.number);
                            assert_eq!(hp, unit.state().health);
                            assert!(hit.contact.distance(unit.state().position) < 240.);
                            assert!(
                                shot.position.distance(hit.contact)
                                    < shot.position.distance(shot.ray_tip().unwrap())
                            );
                        } else if unit.profile().id.as_str() == "pl0000" && hp > unit.state().health {
                            other = Some(shot.number);
                        }
                    },
                ),
            )?;
            blocked += usize::from(shield.is_some());
            behind += usize::from(shield.is_some() && shield == other);
        }
        assert!(
            blocked > 15 && behind > 0,
            "{blocked} blocks, {behind} hits behind"
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn g_black_charges_match_scripts_against_normal_knight() -> Result<()> {
        use capsule_content::definition::battle::Facing;
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        // The same beam reaches the shield from the front and the
        // unprotected body from behind. Let the disc rules choose the hit.
        for facing in [180., 0.] {
            let mut plan = game.setup(game.defaults(), 42)?;
            for (i, id) in ["pl062a", "pl020a"].into_iter().enumerate() {
                let c = &mut plan.teams[i].commanders[0];
                c.squad[0].borg = id.parse()?;
                c.start.place = Place::At([0., 0., if i == 0 { -300. } else { 300. }]);
                c.start.facing = Facing::Angle(if i == 0 { 0. } else { facing });
                c.is_player = true;
                c.port = Some(i);
            }
            let mut reference = game.deploy(plan.clone(), 42, false)?;
            let mut scene = game.deploy(plan, 42, true)?;
            let mut blocked = 0;
            let mut square = false;
            let mut special = false;
            for tick in 0..550 {
                let command = |id: UnitId| UnitCommand {
                    attack: id.index() == 0 && (120..250).contains(&tick),
                    special: id.index() == 0 && (320..475).contains(&tick),
                    ..Default::default()
                };
                reference.battle.advance(command)?;
                let mut shield = false;
                scene.battle.advance_with_contacts(
                    command,
                    |_, _| {},
                    |_| {},
                    || (),
                    |_, _, _| {},
                    (
                        |p, u| (p.position, u.state().health),
                        |(tip, hp), p, u, h| {
                            if p.name == "charge_ray_16" {
                                square = true;
                                assert!(h.strike.pierces);
                                assert_eq!(tip, p.position);
                            }
                            if p.name == "special_charged" {
                                special = true;
                                if h.is_shielded {
                                    shield = true;
                                    blocked += 1;
                                    assert!(h.is_guarded);
                                    assert_eq!(hp, u.state().health);
                                }
                            }
                        },
                    ),
                )?;
                if shield {
                    assert!(scene.battle.hits().is_empty());
                }
                assert_eq!(
                    reference.battle.digest(),
                    scene.battle.digest(),
                    "facing={facing} tick={tick}"
                );
                for ((_, a), (_, b)) in reference.battle.units().zip(scene.battle.units()) {
                    assert_eq!(a.state(), b.state(), "facing={facing} tick={tick}");
                    for key in ["left_guard", "new_guard"] {
                        let read = |unit: &capsule_simulation::battle::BattleUnit| {
                            unit.memory(key).and_then(|v| v.as_float().ok())
                        };
                        assert_eq!(read(a), read(b), "{key} at tick {tick}");
                    }
                }
            }
            assert!(square && special);
            assert_eq!(blocked > 0, facing == 180.);
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn terrain_keeps_visible_surfaces_and_collision() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let lib = &game.library;
        let mut props = BTreeMap::<_, BTreeSet<usize>>::new();
        let mut totals = [0u64; 4];
        let mut verify = |key: &AssetReference, pieces: &[usize]| -> Result<Model> {
            let mut old = lib.model::<Model>(key)?;
            let new = terrain_model(lib, key, pieces)?;
            let size = |model: &Model| model.textures.iter().map(|t| t.pixels.len() as u64).sum::<u64>();
            totals[0] += old.byte_count() as u64;
            totals[1] += new.byte_count() as u64;
            totals[2] += size(&old);
            totals[3] += size(&new);
            old.meshes
                .retain(|m| pieces.is_empty() || pieces.contains(&m.part));
            assert!(old.skeleton == new.skeleton, "{key} joint numbering");
            assert_eq!(old.meshes.len(), new.meshes.len(), "{key}");
            for (a, b) in old.meshes.iter_mut().zip(&new.meshes) {
                let mut left = old.materials[a.material].clone();
                let right = &new.materials[b.material];
                a.material = b.material;
                assert!(a == b, "{key} geometry");
                for (x, y) in left.layers.iter_mut().zip(&right.layers) {
                    assert!(old.textures[x.texture] == new.textures[y.texture], "{key} pixels");
                    x.texture = y.texture;
                }
                assert!(&left == right, "{key} material");
            }
            Ok(new)
        };
        let mut decorated = 0;
        for stage in lib.stages.values() {
            let model = verify(&stage.model, &stage.pieces)?;
            if stage.decor.iter().any(|d| !d.strikable.is_empty()) {
                let margins = game.rules.definition().into();
                let old = Arena::load(&lib.assets, stage, margins)?;
                let new = Arena::load_with_model(&lib.assets, stage, margins, Some(&model))?;
                assert_eq!(old, new, "{}", stage.model);
                decorated += 1;
            }
            for placed in stage.obstacles.iter().flatten() {
                let def = &lib.obstacles[&placed.obstacle];
                let selected = props.entry(&def.scene).or_default();
                selected.insert(def.piece);
                selected.extend(def.base);
            }
        }
        for (key, selected) in &props {
            verify(key, &selected.iter().copied().collect::<Vec<_>>())?;
        }
        eprintln!(
            "{} stages, {decorated} with strikable decor, {} prop archives; model and texture bytes before/after {totals:?}",
            lib.stages.len(),
            props.len()
        );
        Ok(())
    }

    #[cfg(feature = "preview")]
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn story_first_wave_has_the_common_colour_ready_before_the_fight() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let campaign = crate::campaign::Campaign::new(&game, 4)?;
        let plan = campaign.plan(&game, &game.missions[0])?;
        let scene = game.deploy(plan.clone(), 913396737, true)?;
        let mut alternates = BTreeSet::new();
        for step in plan.teams.iter().flat_map(|t| t.waves.iter().flatten()) {
            if let WaveAct::Send(unit) = &step.act
                && let WaveSource::Borg(id) = &unit.source
                && let Some(key) = game.index.borg(id)?.appearances.get("alternate")
            {
                assert!(scene.models.contains_key(key), "{id}");
                alternates.insert(key.clone());
            }
        }
        assert!(!alternates.is_empty() && scene.models.len() <= 6);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn repeated_beam_hits_keep_damage_and_respect_edited_rules() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let mut game = Game::load(crate::paths(disc.into(), content), Path::new(&cache))?;
        let mut selection = game.defaults();
        selection.mission = Some(0);
        selection.player = game
            .roster
            .iter()
            .position(|id| id.as_str() == "pl062a")
            .context("G BLACK")?;
        let run = |game: &Game, native: bool| -> Result<Vec<(u32, u64)>> {
            let mut scene = game.start_with_updates(selection, 284_857_219, native)?;
            let mut contacts = Vec::new();
            // The opening charge can miss. Replay the same four releases
            // as the host benchmark so the test covers sustained contact.
            for tick in 0..1200 {
                scene.tick(UnitCommand {
                    special: tick % 300 < 165,
                    ..Default::default()
                })?;
                if !scene.battle.hits().is_empty()
                    && scene
                        .battle
                        .projectiles()
                        .iter()
                        .any(|p| p.name == "special_charged")
                {
                    contacts.push((tick, scene.battle.digest()));
                }
            }
            Ok(contacts)
        };
        let original = run(&game, false)?;
        assert!(original.len() >= 10);
        assert_eq!(run(&game, true)?, original);
        let id = game.library.rules.keys().next().context("rules")?.clone();
        let rules = Arc::get_mut(&mut game.library)
            .unwrap()
            .rules
            .get_mut(&id)
            .unwrap();
        let (_, damage) = rules
            .hit_damage
            .0
            .iter_mut()
            .find(|(key, _)| key == "damage")
            .context("damage")?;
        *damage = "0.0".to_owned();
        let mut edited = BattleRules::compile(&game.library, &id)?;
        assert!(edited.optimize_unit_updates());
        game.rules = Arc::new(edited);
        let reference = run(&game, false)?;
        assert_ne!(reference, original);
        assert_eq!(run(&game, true)?, reference);
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn edited_rules_keep_the_scripted_path() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let (mut library, _) = crate::cache::load(crate::paths(disc.into(), content), Path::new(&cache))?;
        let id = library.rules.keys().next().context("rules")?.clone();
        assert!(BattleRules::compile(&library, &id)?.optimize_unit_updates());
        let rules = library.rules.get_mut(&id).unwrap();
        let (_, text) = rules
            .tick
            .0
            .iter_mut()
            .find(|(key, _)| key == "roll")
            .context("roll")?;
        *text = "unit.roll * 0.5".to_owned();
        assert!(!BattleRules::compile(&library, &id)?.optimize_unit_updates());
        Ok(())
    }

    // Check the timer at the point the AI actually begins a route. Positions
    // alone can change because of landing, getting hit, or crowd separation.
    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn opening_wave_times_the_new_destination() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("CAPSULE_DISC")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("CAPSULE_CACHE")?;
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let mut game = Game::load(crate::paths(disc.into(), content), Path::new(&cache))?;
        let walk = &mut Arc::get_mut(&mut game.library)
            .unwrap()
            .scripts
            .get_mut(&"mind_walk".parse()?)
            .context("walk script")?
            .script;
        let header = "fn begin_walk() {";
        assert!(walk.contains(header));
        *walk = walk.replacen(
            header,
            r#"fn begin_walk() {
            let timer = this.walk_ticks;
            this.time_walk();
            if this.walk_ticks != timer {
                throw `Walk timer ${timer} does not match destination (${this.walk_ticks})`;
            }"#,
            1,
        );
        let rules = game.library.rules.keys().next().context("rules")?;
        game.rules = Arc::new(BattleRules::compile(&game.library, rules)?);
        let mut selection = game.defaults();
        selection.mission = Some(0);
        let mut scene = game.start(selection, 99_399_340)?;
        let mut moved = [false; 4];
        for _ in 1..=360 {
            scene.tick(UnitCommand::default())?;
            let opponents: Vec<_> = scene
                .battle
                .units()
                .filter(|(_, u)| u.state().team == 1)
                .collect();
            assert_eq!(opponents.len(), 4);
            for (flag, (_, unit)) in moved.iter_mut().zip(opponents) {
                *flag |= unit.input().moves;
            }
        }
        assert!(moved.iter().all(|m| *m));
        Ok(())
    }
}
