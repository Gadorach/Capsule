//! What every test on a real disc starts from.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use capsule_content::definition::battle::{BattlePlan, SquadMember, WaveAct, WaveSource};
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_content::modification::ContentChoices;
use capsule_model::model::Model;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleRules, Forces, UnitOrders, UnitSpawn, draw_groups};
use capsule_simulation::unit::{AnimationFiles, UnitProfile};
use glam::Vec3;

const DISCS_VARIABLE: &str = "CAPSULE_TEST_DISCS";
/// Folder to read the content from, instead of the one of the repository.
const ROOT_VARIABLE: &str = "CAPSULE_TEST_ROOT";
/// Beginnings of the names of the borgs that are tried one by one, separated by commas: all of them without it.
const BORGS_VARIABLE: &str = "CAPSULE_TEST_BORGS";
/// Tilt of the stick that moves a unit without any quick move.
pub const WALK_TILT: f32 = 0.6;

static LIBRARIES: OnceLock<Vec<ContentLibrary>> = OnceLock::new();
/// The rules of the battles of each of them, which take longer to compile than most tests take to run.
static RULES: OnceLock<Vec<Arc<BattleRules>>> = OnceLock::new();

/// Every disc, without any mod.
pub fn libraries() -> &'static [ContentLibrary] {
    LIBRARIES.get_or_init(|| libraries_with("none"))
}

/// Loads every disc with the mods of a folder of the repository.
pub fn libraries_with(modifications: &str) -> Vec<ContentLibrary> {
    libraries_chosen(modifications, &ContentChoices::default())
}

/// Loads every disc with the mods of a folder of the repository and the choices of a player.
pub fn libraries_chosen(modifications: &str, choices: &ContentChoices) -> Vec<ContentLibrary> {
    let modifications = root().join(modifications);
    let discs = discs().into_iter();
    discs.map(|disc| load(disc, &modifications, choices)).collect()
}

/// Loads every disc with the mods of a folder that is filled from the same disc without any mod.
///
/// The folder is made again each time, under the names of the test and of the disc.
pub fn libraries_filled(test: &str, fill: impl Fn(&ContentLibrary, &Path)) -> Vec<ContentLibrary> {
    let fill_and_load = |(number, disc): (usize, PathBuf)| {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(test)
            .join(disc.file_stem().expect("a disc is a file"));
        if folder.exists() {
            fs::remove_dir_all(&folder).expect("a folder of the tests");
        }
        fill(&libraries()[number], &folder);
        load(disc, &folder, &ContentChoices::default())
    };
    discs().into_iter().enumerate().map(fill_and_load).collect()
}

fn root() -> PathBuf {
    std::env::var_os(ROOT_VARIABLE).map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

fn discs() -> Vec<PathBuf> {
    let discs = std::env::var_os(DISCS_VARIABLE).unwrap_or_default();
    let discs = std::env::split_paths(&discs);
    discs.filter(|disc| !disc.as_os_str().is_empty()).collect()
}

fn load(disc: PathBuf, modifications: &Path, choices: &ContentChoices) -> ContentLibrary {
    let paths = ContentPaths {
        content: root().join("content"),
        modifications: vec![modifications.to_owned()],
        disc,
        languages: Vec::new(),
        choices: choices.clone(),
        shared: None,
        carried: Vec::new(),
    };
    ContentLibrary::load(&paths).expect("the disc is supported")
}

/// The borgs of a disc, one of which is defeated soon.
pub fn with_frail(library: ContentLibrary, borg: &str) -> ContentLibrary {
    with_health(library, borg, 60)
}

/// The borgs of a disc, one of which has other hit points.
pub fn with_health(mut library: ContentLibrary, borg: &str, left: u32) -> ContentLibrary {
    let borg = borg.parse().expect("a valid name");
    let borg = library.borgs.get_mut(&borg).expect("a known borg");
    for health in borg.health.values_mut().flatten() {
        *health = left;
    }
    library
}

/// The borgs that are tried one by one.
pub fn tried_borgs(library: &ContentLibrary) -> Vec<(&DefinitionId, &BorgDefinition)> {
    let names = std::env::var(BORGS_VARIABLE).unwrap_or_default();
    let is_tried = |id: &DefinitionId| names.split(',').any(|name| id.as_str().starts_with(name));
    library.borgs.iter().filter(|(id, _)| is_tried(id)).collect()
}

/// The rules of the battles of a library, compiled only once for the ones every test shares.
pub fn rules_of(library: &ContentLibrary) -> Arc<BattleRules> {
    let shared = LIBRARIES.get().and_then(|libraries| {
        let place = libraries.iter().position(|known| std::ptr::eq(known, library))?;
        Some(&RULES.get_or_init(|| libraries.iter().map(compiled).collect())[place])
    });
    shared.map_or_else(|| compiled(library), Arc::clone)
}

fn compiled(library: &ContentLibrary) -> Arc<BattleRules> {
    let id = library.rules.keys().next().expect("rules");
    Arc::new(BattleRules::compile(library, id).expect("valid rules"))
}

/// An empty battle on the first stage.
pub fn battle(library: &ContentLibrary) -> Battle {
    let rules = library.rules.values().next().expect("rules");
    let stage = library.stages.values().next().expect("a stage");
    let arena = Arena::load(&library.assets, stage, rules.into()).expect("a valid stage");
    battle_in(library, arena)
}

/// An empty battle in an arena.
pub fn battle_in(library: &ContentLibrary, arena: Arena) -> Battle {
    Battle::new(rules_of(library), arena)
}

/// A unit in the middle of the stage, a little above the floor.
pub fn spawn(library: &ContentLibrary, battle: &mut Battle, id: &DefinitionId) -> UnitSpawn {
    Spawner::new(library).spawn(battle, id)
}

/// Makes units, and keeps what it has read for the next ones.
pub struct Spawner<'a> {
    library: &'a ContentLibrary,
    animations: AnimationFiles<'a>,
    profiles: BTreeMap<DefinitionId, Arc<UnitProfile>>,
}

impl<'a> Spawner<'a> {
    pub fn new(library: &'a ContentLibrary) -> Self {
        Self {
            library,
            animations: AnimationFiles::new(&library.assets),
            profiles: BTreeMap::new(),
        }
    }

    /// An empty battle on the first stage.
    pub fn battle(&self) -> Battle {
        battle(self.library)
    }

    /// A unit in the middle of the stage, a little above the floor.
    ///
    /// The battle also knows what it turns into.
    pub fn spawn(&mut self, battle: &mut Battle, id: &DefinitionId) -> UnitSpawn {
        let library = self.library;
        let forms = library.with_forms(id);
        let profiles: Vec<_> = forms.into_keys().map(|form| self.profile(form)).collect();
        battle.add_profiles(profiles);
        Self::unit(battle, self.profile(id))
    }

    /// A unit whose borg has been changed, in the middle of the stage, a little above the floor.
    pub fn spawn_borg(&mut self, battle: &Battle, id: &DefinitionId, borg: BorgDefinition) -> UnitSpawn {
        Self::unit(battle, self.load(id, borg))
    }

    fn unit(battle: &Battle, profile: Arc<UnitProfile>) -> UnitSpawn {
        let floor = battle.arena().floor_at(0.0, 0.0, f32::MAX);
        UnitSpawn {
            colour: profile.borg.default_colour.clone(),
            profile,
            level: 0,
            team: 0,
            mind: None,
            stand_in: None,
            orders: UnitOrders::default(),
            commander: None,
            manner: 0,
            is_first: true,
            is_free: false,
            position: Vec3::Y * (floor.height + 300.0),
            facing: Heading::default(),
            arrival: None,
        }
    }

    /// What a unit of a borg is made from.
    pub fn profile(&mut self, id: &DefinitionId) -> Arc<UnitProfile> {
        if let Some(profile) = self.profiles.get(id) {
            return Arc::clone(profile);
        }
        let profile = self.load(id, self.library.borgs[id].clone());
        self.profiles.insert(id.clone(), Arc::clone(&profile));
        profile
    }

    fn load(&mut self, id: &DefinitionId, borg: BorgDefinition) -> Arc<UnitProfile> {
        let model = &borg.appearances[&borg.default_colour];
        let skeleton = self
            .library
            .assets
            .decode::<Model>(model)
            .expect("a model")
            .skeleton;
        let profile = UnitProfile::load(&mut self.animations, id.clone(), borg, skeleton);
        Arc::new(profile.expect("a valid borg"))
    }
}

/// A mission against the machine, the player having only these borgs.
pub fn mission(library: &ContentLibrary, name: &str, squad: &[&str], seed: u64) -> Battle {
    mission_with(library, name, seed, |plan| {
        let player = &mut plan.teams[0].commanders;
        player.truncate(1);
        player[0].squad = squad.iter().map(|borg| member(borg)).collect();
    })
}

/// A borg of a squad, as its commander has it.
pub fn member(borg: &str) -> SquadMember {
    SquadMember {
        borg: borg.parse().expect("a valid name"),
        colour: None,
        level: None,
        health: None,
    }
}

/// A mission whose plan has been changed.
pub fn mission_with(
    library: &ContentLibrary,
    name: &str,
    seed: u64,
    change: impl FnOnce(&mut BattlePlan),
) -> Battle {
    let mut plan = library.missions[&name.parse().expect("a valid name")]
        .battle
        .clone();
    draw_groups(&mut plan, &library.groups, 0);
    change(&mut plan);
    let stage = &library.stages[&plan.stage];
    let margin = library.rules.values().next().expect("rules").into();
    let arena = Arena::load(&library.assets, stage, margin).expect("a valid stage");
    let mut battle = battle_in(library, arena);

    let mut spawner = Spawner::new(library);
    for team in &plan.teams {
        let squads = team.commanders.iter().flat_map(|commander| &commander.squad);
        let waves = team.waves.iter().flatten().filter_map(|step| match &step.act {
            WaveAct::Send(unit) => match &unit.source {
                WaveSource::Borg(borg) => Some(borg),
                WaveSource::Group(_) => None,
            },
            _ => None,
        });
        let last_resort = battle.rules().definition().force.last_resort.clone();
        let last_resort = last_resort.iter().filter(|_| team.outlives_squads);
        for borg in squads.map(|member| &member.borg).chain(waves).chain(last_resort) {
            spawner.spawn(&mut battle, borg);
        }
    }
    let (mind, _) = library.minds.first_key_value().expect("a mind");
    let forces = Forces {
        plan,
        mind: mind.clone(),
        seed,
    };
    battle.deploy(forces).expect("a battle");
    battle
}
