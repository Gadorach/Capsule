//! The garden of a mod: what stands on its lawn, what one can climb there, and a battle in which the machine plays everyone.

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::LazyLock;

use capsule_content::definition::StageDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::obstacle::{ObstacleTurns, PlacedObstacle};
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_simulation::angle::Heading;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleEvent, Obstacle, ObstaclePhase, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::duel::attack_every;
use crate::support::{Spawner, WALK_TILT, battle_in, libraries_chosen, spawn};

const MOD: &str = "giant_battle";
/// The mod it needs.
const NEEDED_MOD: &str = "modes";
const STAGE: &str = "giant_garden";
/// Lists of starting places in the free values of the stage.
const CAMPS: &str = "bases";
const SPREAD: &str = "spread";
const CAMP_SIZE: usize = 8;
/// Lists of what can be broken, the last one having every kind.
const LISTS: usize = 4;
/// What each list has at least.
const FEWEST_OBSTACLES: usize = 35;
/// What is there at the same time at most.
const MOST_AT_ONCE: usize = 20;
/// How far someone goes from an obstacle that has come out of the ground under them, which is wider than any of them.
const WAY_OUT: f32 = 600.0;
const WAY_OUT_TICKS: usize = 400;
/// Tanks, flyers, small ones, giants and usual ones.
const BORGS: [&str; 16] = [
    "pl0615", "pl0c00", "pl0a00", "pl0500", "pl0f05", "pl0d00", "pl0000", "pl0c04", "pl0900", "pl0804",
    "pl0503", "pl0504", "pl050d", "pl0d03", "pl0b00", "pl0c02",
];
/// Health that nobody loses before the end.
const ENDLESS_HEALTH: u32 = 60000;
const BATTLE_TICKS: usize = 1500;
/// Ticks in which a unit has to leave the place where it is, and how far.
const STAY_TICKS: usize = 900;
const STAY_DISTANCE: f32 = 150.0;
/// How far from its starting place each borg goes, the slow tank that stops to shoot included.
const LEFT_DISTANCE: f32 = 2000.0;
/// How far most of them go, and how many at least.
const CROSSED_DISTANCE: f32 = 5000.0;
const FEWEST_CROSSINGS: usize = 12;
/// How far under the ground some borgs run.
const DIVE_DEPTH: f32 = 100.0;
const WALKER: &str = "pl0615";
const GIANT: &str = "pl0500";
/// Ticks a giant takes at most.
const WALK_TICKS: usize = 3600;
/// Difference of height between a place and the floor under it.
const PLACE_GAP: f32 = 25.0;
/// Free space around an obstacle, seen in this many ways and at this height.
const FREE_DISTANCE: f32 = 400.0;
const WAYS: u8 = 16;
const SIGHT_HEIGHT: f32 = 150.0;
/// Least distance between a starting place and an obstacle, and between two obstacles.
const START_DISTANCE: f32 = 900.0;
const OBSTACLE_DISTANCE: f32 = 400.0;
/// From where a soldier shoots at an obstacle, and the longest time it takes to break it.
const SHOT_DISTANCE: f32 = 700.0;
const BREAKING_TICKS: u32 = 3000;

/// A walk straight ahead, on X and from one Z to another, over something of a given height.
struct Walk {
    x: f32,
    start: f32,
    end: f32,
    top: f32,
}

/// Up to the tower of the slide, then across the water of the swimming pool.
const WALKS: [Walk; 2] = [
    Walk {
        x: -3400.0,
        start: 8000.0,
        end: 12900.0,
        top: 3190.0,
    },
    Walk {
        x: 10200.0,
        start: -9600.0,
        end: -1000.0,
        top: 50.0,
    },
];

static LIBRARIES: LazyLock<Vec<ContentLibrary>> = LazyLock::new(|| {
    let mut libraries = libraries_chosen(
        "mods",
        &ContentChoices {
            modifications: BTreeMap::from([(id(NEEDED_MOD), true), (id(MOD), true)]),
            ..ContentChoices::default()
        },
    );
    for library in &mut libraries {
        let borgs = library.borgs.values_mut();
        for health in borgs.flat_map(|borg| borg.health.values_mut().flatten()) {
            *health = ENDLESS_HEALTH;
        }
    }
    libraries
});

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

fn stage(library: &ContentLibrary) -> &StageDefinition {
    &library.stages[&id(STAGE)]
}

fn turns(library: &ContentLibrary) -> ObstacleTurns {
    stage(library).obstacle_turns.expect("groups that take turns")
}

fn garden(library: &ContentLibrary) -> Battle {
    let rules = library.rules.values().next().expect("rules");
    let arena = Arena::load(&library.assets, stage(library), rules.into());
    battle_in(library, arena.expect("a valid stage"))
}

fn places(list: &toml::Value) -> Vec<Vec3> {
    let places = list.clone().try_into::<Vec<[f32; 3]>>();
    places.expect("places").into_iter().map(Vec3::from).collect()
}

/// The two camps, then the places all over the garden.
fn starting_places(library: &ContentLibrary) -> Vec<Vec<Vec3>> {
    let extra = &stage(library).extra;
    let camps = extra[CAMPS].as_array().expect("two camps");
    camps.iter().chain([&extra[SPREAD]]).map(places).collect()
}

fn assert_on_the_ground(battle: &Battle, name: &str, place: Vec3) {
    let floor = battle.arena().floor_at(place.x, place.z, place.y + PLACE_GAP);
    assert!(
        (floor.height - place.y).abs() < PLACE_GAP && battle.arena().is_inside(place),
        "{name} at {place}: {}",
        floor.height
    );
}

#[test]
fn everyone_starts_on_the_ground() {
    for library in LIBRARIES.iter() {
        let battle = garden(library);
        let groups = starting_places(library);
        let sizes: Vec<_> = groups.iter().map(Vec::len).collect();
        assert_eq!(sizes, [CAMP_SIZE, CAMP_SIZE, 2 * CAMP_SIZE]);
        for place in groups.into_iter().flatten() {
            assert_on_the_ground(&battle, "a start", place);
        }
    }
}

#[test]
fn what_can_be_broken_stands_on_the_lawn() {
    for library in LIBRARIES.iter() {
        let battle = garden(library);
        let starts: Vec<_> = starting_places(library).into_iter().flatten().collect();
        let lists = &stage(library).obstacles;
        assert_eq!(lists.len(), LISTS);
        for list in lists {
            assert!(list.len() >= FEWEST_OBSTACLES);
            let places: Vec<_> = list.iter().map(|placed| Vec3::from(placed.position)).collect();
            for (index, (placed, &place)) in list.iter().zip(&places).enumerate() {
                let name = &placed.obstacle;
                assert_on_the_ground(&battle, name.as_str(), place);
                let eye = place + Vec3::Y * SIGHT_HEIGHT;
                for way in 0..WAYS {
                    let way = Vec2::from_angle(f32::from(way) / f32::from(WAYS) * TAU) * FREE_DISTANCE;
                    let end = eye + Vec3::new(way.x, 0.0, way.y);
                    let stop = battle.arena().obstruction(eye, end);
                    assert!(stop.is_none(), "{name} at {place}: {stop:?}");
                }
                let from = |other: &Vec3| other.xz().distance(place.xz());
                assert!(starts.iter().all(|start| from(start) > START_DISTANCE));
                assert!(
                    places[..index]
                        .iter()
                        .all(|other| from(other) > OBSTACLE_DISTANCE)
                );
            }
        }
    }
}

/// One obstacle of each kind, at its first place in the garden.
fn first_of_each_kind(library: &ContentLibrary) -> Vec<&PlacedObstacle> {
    let mut known = BTreeSet::new();
    let placed = stage(library).obstacles.iter().flatten();
    placed.filter(|placed| known.insert(&placed.obstacle)).collect()
}

#[test]
fn each_kind_breaks_and_comes_back() {
    for library in LIBRARIES.iter() {
        for placed in first_of_each_kind(library) {
            let name = &placed.obstacle;
            let definition = &library.obstacles[name];
            let mut battle = garden(library);
            battle.place_obstacles(vec![Obstacle::new(definition.clone(), placed)]);
            let soldier = UnitSpawn {
                position: Vec3::from(placed.position) - Vec3::Z * SHOT_DISTANCE,
                facing: Heading::default(),
                ..spawn(library, &mut battle, &id(WALKER))
            };
            battle.spawn(soldier).expect("a borg that starts");
            let press = attack_every(10);
            let broken = BattleEvent::ObstacleBroken { obstacle: 0 };
            let breaks = (0..BREAKING_TICKS).any(|tick| {
                battle.advance(|_| press(tick)).expect("no script fails");
                battle.events().contains(&broken)
            });
            assert!(breaks, "{name} has {} left", battle.obstacles()[0].health());
            assert!(!battle.obstacles()[0].is_there(), "{name}");
            assert_eq!(battle.debris().len(), definition.debris.len(), "{name}");
            let returns = definition.returns.expect("it comes back");
            for _ in 0..=returns.wait_ticks + returns.rise_ticks {
                let nothing = |_| UnitCommand::default();
                battle.advance(nothing).expect("no script fails");
            }
            let obstacle = &battle.obstacles()[0];
            assert_eq!(obstacle.phase(), ObstaclePhase::Standing, "{name}");
            assert_eq!(obstacle.health(), definition.health, "{name}");
        }
    }
}

/// A garden with the obstacles of a list, the groups of which take turns.
fn garden_with(library: &ContentLibrary, list: usize) -> Battle {
    let mut battle = garden(library);
    let obstacles = Obstacle::of_list(library, &id(STAGE), list);
    battle.place_obstacles(obstacles.expect("known obstacles"));
    battle.turn_obstacles(turns(library));
    battle
}

/// The groups that stand, whole.
fn standing_groups(battle: &Battle) -> BTreeSet<usize> {
    let obstacles = battle.obstacles().iter();
    let standing = obstacles.filter(|obstacle| obstacle.phase() == ObstaclePhase::Standing);
    standing.filter_map(Obstacle::group).collect()
}

#[test]
fn only_some_of_the_groups_are_there_and_all_of_them_come() {
    for library in LIBRARIES.iter() {
        let rules = turns(library);
        for list in 0..LISTS {
            let mut battle = garden_with(library, list);
            let all: Option<BTreeSet<_>> = battle.obstacles().iter().map(Obstacle::group).collect();
            let all = all.expect("a group for each obstacle");
            let mut seen = standing_groups(&battle);
            assert_eq!(seen.len(), rules.groups);
            for _ in 0..all.len() * rules.ticks as usize {
                let nothing = |_| UnitCommand::default();
                battle.advance(nothing).expect("no script fails");
                let standing = standing_groups(&battle);
                assert!(standing.len() <= rules.groups);
                let whole = battle.obstacles().iter();
                let whole = whole.filter(|obstacle| obstacle.phase() == ObstaclePhase::Standing);
                assert!(whole.count() <= MOST_AT_ONCE);
                seen.extend(standing);
            }
            assert_eq!(seen, all, "list {list}");
        }
    }
}

#[test]
fn one_leaves_an_obstacle_that_comes_out_of_the_ground_under_them() {
    for library in LIBRARIES.iter() {
        for (list, borg) in (0..LISTS).flat_map(|list| [(list, WALKER), (list, GIANT)]) {
            let mut battle = garden_with(library, list);
            let next = Some(turns(library).groups);
            let coming = battle
                .obstacles()
                .iter()
                .position(|obstacle| obstacle.group() == next);
            let coming = coming.expect("a next group");
            let place = battle.obstacles()[coming].position();
            let unit = UnitSpawn {
                position: place,
                facing: Heading::default(),
                ..spawn(library, &mut battle, &id(borg))
            };
            let unit = battle.spawn(unit).expect("a borg that starts");
            while battle.obstacles()[coming].phase() != ObstaclePhase::Standing {
                let nothing = |_| UnitCommand::default();
                battle.advance(nothing).expect("no script fails");
            }
            let ahead = UnitCommand {
                stick: Vec2::Y * WALK_TILT,
                ..UnitCommand::default()
            };
            for _ in 0..WAY_OUT_TICKS {
                battle.advance(|_| ahead).expect("no script fails");
            }
            let end = battle.unit(unit).expect("the unit").state().position;
            assert!(
                end.distance(place) > WAY_OUT,
                "{borg} is still at {end}, near {place}"
            );
        }
    }
}

#[test]
fn one_walks_up_to_the_slide_and_on_the_water() {
    for library in LIBRARIES.iter() {
        for (walk, borg) in WALKS.iter().flat_map(|walk| [(walk, WALKER), (walk, GIANT)]) {
            let mut battle = garden(library);
            let unit = UnitSpawn {
                position: Vec3::new(walk.x, 0.0, walk.start),
                facing: Heading::default(),
                ..spawn(library, &mut battle, &id(borg))
            };
            let unit = battle.spawn(unit).expect("a borg that starts");
            let ahead = UnitCommand {
                stick: Vec2::Y * WALK_TILT,
                ..UnitCommand::default()
            };
            let mut highest = 0.0_f32;
            let mut end = Vec3::NEG_INFINITY;
            for _ in 0..WALK_TICKS {
                battle.advance(|_| ahead).expect("no script fails");
                end = battle.unit(unit).expect("the unit").state().position;
                highest = highest.max(end.y);
                if end.z >= walk.end {
                    break;
                }
            }
            assert!(
                highest >= walk.top,
                "{borg} only climbs to {highest} and ends at {end}"
            );
            assert!(end.z >= walk.end, "{borg} stops at {end}");
        }
    }
}

#[test]
fn sixteen_cross_the_lawn_and_nobody_falls_out_or_stays_stuck() {
    for library in LIBRARIES.iter() {
        let mut battle = garden_with(library, LISTS - 1);
        let mut spawner = Spawner::new(library);
        let (mind, _) = library.minds.first_key_value().expect("a mind");
        let camps = starting_places(library).into_iter().take(2).flatten();
        let mut units = Vec::new();
        for (number, (place, borg)) in camps.zip(BORGS).enumerate() {
            let mut unit = spawner.spawn(&mut battle, &id(borg));
            unit.team = number / CAMP_SIZE;
            unit.position = place;
            unit.mind = Some(mind.clone());
            let unit = battle.spawn(unit).expect("a borg that starts");
            units.push(Watched {
                borg,
                start: place,
                furthest: 0.0,
                last_place: place,
                last_move: 0,
                unit,
            });
        }
        for tick in 0..BATTLE_TICKS {
            battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
            for watched in &mut units {
                watched.look(&battle, tick);
            }
        }
        for Watched { borg, furthest, .. } in &units {
            assert!(*furthest > LEFT_DISTANCE, "{borg} only goes {furthest} away");
        }
        let crossings = units.iter().filter(|watched| watched.furthest > CROSSED_DISTANCE);
        let crossings = crossings.count();
        assert!(crossings >= FEWEST_CROSSINGS, "only {crossings} cross the lawn");
    }
}

/// A unit that the machine plays, and where it has been.
struct Watched {
    borg: &'static str,
    unit: UnitId,
    start: Vec3,
    /// Greatest distance from its start.
    furthest: f32,
    last_place: Vec3,
    last_move: usize,
}

impl Watched {
    fn look(&mut self, battle: &Battle, tick: usize) {
        let borg = self.borg;
        let place = battle.unit(self.unit).expect("the unit").state().position;
        assert!(battle.arena().is_inside(place), "{borg} is out at {place}");
        let ground = battle.arena().floor_at(place.x, place.z, f32::MIN).height;
        assert!(
            place.y >= ground - DIVE_DEPTH,
            "{borg} is under the ground at {place}"
        );
        self.furthest = self.furthest.max(place.distance(self.start));
        if place.distance(self.last_place) > STAY_DISTANCE {
            (self.last_place, self.last_move) = (place, tick);
        }
        assert!(
            tick - self.last_move < STAY_TICKS,
            "{borg} stays at {place} since {}",
            self.last_move
        );
    }
}
