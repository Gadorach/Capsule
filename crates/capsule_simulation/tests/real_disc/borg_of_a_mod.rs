//! A borg and a place that a mod brings, in a battle.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3};

use crate::attacks::{attacks_of, failed_charges};
use crate::support::{WALK_TILT, battle_in, libraries_chosen, spawn};

/// The mod, which has given its name to the borg too.
const MOD: &str = "g_blue";
/// The borg it comes from.
const SOURCE: &str = "pl0615";
const STAGE: &str = "bathroom";
/// The foot of the board that leans on the bathtub, how far its end is, and how high.
const BOARD: Vec3 = Vec3::new(-1550.0, 60.0, -500.0);
const RIM: f32 = 1300.0;
/// Height of the water in the bathtub.
const WATER: f32 = 900.0;
const CLIMB_TICKS: usize = 420;
/// Ticks in which a special attack lets everything go.
const SPECIAL_TICKS: usize = 150;
const BEAMS: usize = 4;
/// Start of the names of those beams.
const ROLE: &str = "special";

static LIBRARIES: LazyLock<Vec<ContentLibrary>> = LazyLock::new(|| {
    libraries_chosen(
        "server_mods",
        &ContentChoices {
            modifications: BTreeMap::from([(id(MOD), true)]),
            ..ContentChoices::default()
        },
    )
});

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

fn bathroom(library: &ContentLibrary) -> Battle {
    let rules = library.rules.values().next().expect("rules");
    let arena = Arena::load(&library.assets, &library.stages[&id(STAGE)], rules.into());
    battle_in(library, arena.expect("a valid stage"))
}

#[test]
fn it_climbs_the_board_and_walks_on_the_water() {
    for library in LIBRARIES.iter() {
        let mut battle = bathroom(library);
        let unit = UnitSpawn {
            position: BOARD,
            facing: Heading::default(),
            ..spawn(library, &mut battle, &id(MOD))
        };
        let unit = battle.spawn(unit).expect("a borg that starts");
        let ahead = UnitCommand {
            stick: Vec2::Y * WALK_TILT,
            ..UnitCommand::default()
        };
        let mut heights = Vec::new();
        for _ in 0..CLIMB_TICKS {
            battle.advance(|_| ahead).expect("no script fails");
            heights.push(battle.unit(unit).expect("the unit").state().position.y);
        }
        let highest = heights.iter().copied().fold(0.0, f32::max);
        assert!(highest >= RIM, "it only climbs to {highest}");
        let last = *heights.last().expect("a tick");
        assert!((last - WATER).abs() < 1.0, "it ends at {last}");
    }
}

#[test]
fn each_of_its_attacks_starts_and_ends_whatever_it_was_doing() {
    for library in LIBRARIES.iter() {
        let own = id(MOD);
        let attacks = attacks_of(library, &own);
        let played = attacks.iter().flat_map(|(_, attack)| attack.roles.keys());
        let played: BTreeSet<_> = played.map(String::as_str).collect();
        assert!(
            played.contains("special") && played.contains("special_in_air"),
            "{played:?}"
        );
        let endless: Vec<_> = attacks.iter().filter(|(_, attack)| !attack.is_over).collect();
        assert!(endless.is_empty(), "{endless:#?}");
        let failures = failed_charges(library, &own, &library.borgs[&own]);
        assert!(failures.is_empty(), "{failures:#?}");
    }
}

#[test]
fn its_special_attack_follows_its_target_with_four_beams() {
    for library in LIBRARIES.iter() {
        let [own, source] = [MOD, SOURCE].map(|name| &library.borgs[&id(name)]);
        assert!(own.movement.run.speed > source.movement.run.speed);
        assert_eq!(own.sequences, source.sequences);

        let mut battle = bathroom(library);
        let mut target = spawn(library, &mut battle, &id(SOURCE));
        target.team = 1;
        target.position += Vec3::Z * 1500.0;
        let target = battle.spawn(target).expect("a borg that starts");
        let unit = spawn(library, &mut battle, &id(MOD));
        let unit = battle.spawn(unit).expect("a borg that starts");
        for _ in 0..60 {
            battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
        }
        let health = |battle: &Battle| battle.unit(target).expect("the target").state().health;
        let whole = health(&battle);
        let mut beams = 0;
        for tick in 0..SPECIAL_TICKS {
            let command = UnitCommand {
                special: tick < 2,
                ..UnitCommand::default()
            };
            let resting = UnitCommand::default();
            battle
                .advance(|other| if other == unit { command } else { resting })
                .expect("no script fails");
            let there = battle.projectiles().iter();
            beams = beams.max(there.filter(|shot| shot.name.starts_with(ROLE)).count());
        }
        assert_eq!(beams, BEAMS);
        assert!(health(&battle) < whole);
    }
}
