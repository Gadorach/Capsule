//! What stands on the stages and can be broken.

use capsule_content::definition::borg::combat::{Shape, Volume};
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::obstacle::{ObstacleDefinition, PlacedObstacle};
use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleEvent, Obstacle, ObstaclePhase, UnitSpawn, Viewer};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3};

use crate::duel::attack_every;
use crate::support::{WALK_TILT, battle, battle_in, libraries, spawn};

/// A borg that shoots straight ahead and strikes.
const SOLDIER: &str = "pl0615";
const DISTANCE: f32 = 500.0;
/// Longest time the soldier takes to break an obstacle.
const BREAKING_TICKS: u32 = 3000;
/// Ticks before a unit stands.
const LANDING_TICKS: u32 = 240;
/// Ticks for which it walks over an obstacle.
const WALK_TICKS: u32 = 60;
const NEARLY: f32 = 0.01;
/// Ticks each of the two balls of an obstacle that breaks is seen.
const PUFF_TICKS: [usize; 2] = [8, 30];

/// An obstacle in front of the middle of the stage.
fn placed(battle: &Battle, id: &DefinitionId, distance: f32) -> PlacedObstacle {
    let position = Vec3::new(
        0.0,
        battle.arena().floor_at(0.0, distance, f32::MAX).height,
        distance,
    );
    PlacedObstacle {
        obstacle: id.clone(),
        position: position.to_array(),
        base_position: position.to_array(),
        turn: 0.0,
        group: None,
    }
}

/// Middle of the upper face of a platform, from the place of its obstacle.
fn top_of(platform: &Volume) -> Vec3 {
    let half_height = match platform.shape {
        Shape::Cylinder { half_height, .. } => half_height,
        Shape::Box { half_size } => half_size[1],
        shape => panic!("nobody stands on {shape:?}"),
    };
    Vec3::from_array(platform.centre) + Vec3::Y * half_height
}

/// A battle with an obstacle, and a borg that looks at it.
fn facing(library: &ContentLibrary, id: &DefinitionId, definition: &ObstacleDefinition) -> (Battle, UnitId) {
    let mut battle = battle(library);
    let placed = placed(&battle, id, DISTANCE);
    battle.place_obstacles(vec![Obstacle::new(definition.clone(), &placed)]);
    let soldier = SOLDIER.parse().expect("a valid name");
    let soldier = spawn(library, &mut battle, &soldier);
    let soldier = battle.spawn(soldier).expect("a borg that starts");
    (battle, soldier)
}

/// Which of the balls of an obstacle that breaks is seen in its middle.
fn shown_puff(battle: &Battle) -> Option<usize> {
    let middle = battle.obstacles()[0].placement(1.0).translation;
    let mut effects = battle.effects().iter();
    let puff = effects.find(|effect| effect.id.as_str() == "obstacle_puff")?;
    let viewer = Viewer {
        eye: Vec3::Z,
        height: Vec3::Y,
    };
    let sights = puff.sights(viewer, 1.0);
    assert!(sights.len() == 1 && sights[0].placement.translation.abs_diff_eq(middle, NEARLY));
    let mut pieces = puff.definition().pieces.iter();
    pieces.position(|piece| piece.piece == sights[0].piece)
}

#[test]
fn every_list_of_every_stage_can_be_shown() {
    for library in libraries() {
        let furnished = library
            .stages
            .values()
            .filter(|stage| !stage.obstacles.is_empty());
        assert!(furnished.count() > library.stages.len() / 2);
        for (id, stage) in &library.stages {
            for list in 0..stage.obstacles.len() {
                let obstacles = Obstacle::of_list(library, id, list).expect("known obstacles");
                for obstacle in obstacles {
                    let definition = obstacle.definition();
                    let scene = library.assets.decode::<SceneFile>(&definition.scene);
                    let pieces = scene.expect("a scene").pieces.len();
                    let debris = definition.debris.iter().map(|debris| debris.piece);
                    let shown = debris.chain(definition.base).chain([definition.piece]);
                    for piece in shown {
                        assert!(piece < pieces, "{id} {list}: {piece} of {pieces}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_borg_breaks_every_obstacle_and_most_come_back() {
    for library in libraries() {
        assert!(!library.obstacles.is_empty());
        for (id, definition) in &library.obstacles {
            let (mut battle, _) = facing(library, id, definition);
            let broken = BattleEvent::ObstacleBroken { obstacle: 0 };
            let press = attack_every(10);
            let breaks = (0..BREAKING_TICKS).any(|tick| {
                battle.advance(|_| press(tick)).expect("no script fails");
                battle.events().contains(&broken)
            });
            assert!(breaks, "{id} has {} left", battle.obstacles()[0].health());
            assert_eq!(battle.debris().len(), definition.debris.len(), "{id}");
            assert_eq!(shown_puff(&battle), Some(0), "{id}");
            let Some(returns) = definition.returns else {
                continue;
            };
            let mut puffs = Vec::new();
            for _ in 0..=returns.wait_ticks + returns.rise_ticks {
                assert_ne!(battle.obstacles()[0].phase(), ObstaclePhase::Standing, "{id}");
                battle
                    .advance(|_| UnitCommand::default())
                    .expect("no script fails");
                puffs.push(shown_puff(&battle));
            }
            let of = |position| puffs.iter().filter(|&&puff| puff == Some(position)).count();
            assert_eq!((of(0), of(1)), (PUFF_TICKS[0] - 1, PUFF_TICKS[1]), "{id}");
            let obstacle = &battle.obstacles()[0];
            assert_eq!(obstacle.phase(), ObstaclePhase::Standing, "{id}");
            assert_eq!(obstacle.health(), definition.health, "{id}");
        }
    }
}

#[test]
fn a_borg_stands_on_the_platforms_of_an_obstacle() {
    for library in libraries() {
        for (id, definition) in &library.obstacles {
            for platform in &definition.platforms {
                let mut battle = battle(library);
                let placed = placed(&battle, id, 0.0);
                battle.place_obstacles(vec![Obstacle::new(definition.clone(), &placed)]);
                let soldier = SOLDIER.parse().expect("a valid name");
                let soldier = spawn(library, &mut battle, &soldier);
                let top = Vec3::from_array(placed.position) + top_of(platform);
                let soldier = UnitSpawn {
                    position: top + Vec3::Y * 100.0,
                    ..soldier
                };
                let soldier = battle.spawn(soldier).expect("a borg that starts");
                for _ in 0..LANDING_TICKS {
                    battle
                        .advance(|_| UnitCommand::default())
                        .expect("no script fails");
                }
                let unit = battle.unit(soldier).expect("the unit");
                let feet = unit.state().position;
                let body = unit.profile().borg.body.of_size(unit.state().size);
                let sole = feet.y - body.footing().unwrap_or_default();
                let ground = placed.position[1];
                // Another platform may be over this one.
                let is_on_one = definition
                    .platforms
                    .iter()
                    .any(|platform| (sole - ground - top_of(platform).y).abs() < NEARLY);
                assert!(is_on_one && sole > top.y - 1.0, "{id}: {feet} instead of {top}");
                for _ in 0..WALK_TICKS {
                    let walk = |_| UnitCommand {
                        stick: Vec2::Y * WALK_TILT,
                        ..UnitCommand::default()
                    };
                    battle.advance(walk).expect("no script fails");
                    let state = battle.unit(soldier).expect("the unit").state();
                    let place = state.position;
                    let below = battle.arena().ground_at(place.x, place.z, sole + 1.0).height;
                    let is_there = (below - sole).abs() < NEARLY;
                    assert!(
                        !is_there || state.grounded && (place.y - feet.y).abs() < NEARLY,
                        "{id}: {place} over {below}"
                    );
                }
            }
        }
    }
}

#[test]
fn no_obstacle_stands_under_the_floor() {
    for library in libraries() {
        let margins = library.rules.values().next().expect("rules");
        for (id, stage) in &library.stages {
            let arena = Arena::load(&library.assets, stage, margins.into()).expect("a valid stage");
            let battle = battle_in(library, arena);
            for placed in stage.obstacles.iter().flatten() {
                let [x, y, z] = placed.position;
                let floor = battle.arena().floor_at(x, z, f32::MAX).height;
                assert!((y - floor).abs() < DISTANCE, "{id}: {y} on a floor at {floor}");
            }
        }
    }
}
