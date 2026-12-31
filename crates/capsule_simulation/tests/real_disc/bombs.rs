//! The bomb that a robot throws, takes back or drops.

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

const ROBOT: &str = "pl0407";
const BOMB: &str = "special";
/// Borg that beats the robot.
const SHOOTER: &str = "pl0000";
const TICKS_BETWEEN_SHOTS: u32 = 20;
/// Longer than the shooter takes to beat the robot.
const FIGHT_TICKS: u32 = 10_000;
/// Distance the robot throws its bomb from.
const FAR: f32 = 900.0;
/// Longer than a bomb flies and falls.
const FLIGHT_TICKS: u32 = 400;
/// Longer than a bomb lies on the ground.
const LONGEST_TICKS: u32 = 2000;

fn duel(library: &ContentLibrary) -> Duel {
    Duel::new(library, &ROBOT.parse().expect("a valid name"), FAR)
}

fn throw(duel: &mut Duel) {
    let asks = |tick| UnitCommand {
        special: tick == 0,
        ..UnitCommand::default()
    };
    duel.run(FLIGHT_TICKS, asks);
}

fn bomb(duel: &Duel) -> Option<&Projectile> {
    duel.battle.projectiles().iter().find(|shot| shot.name == BOMB)
}

fn bombs_left(duel: &Duel) -> u32 {
    duel.state(duel.fighter).ammunition[BOMB].count
}

#[test]
fn a_bomb_explodes_once_it_has_lain_on_the_ground() {
    for library in libraries() {
        let mut duel = duel(library);
        throw(&mut duel);
        let place = bomb(&duel).expect("a bomb").position;
        duel.run(1, |_| UnitCommand::default());
        assert_eq!(bomb(&duel).expect("a bomb").position, place);
        assert_eq!(bombs_left(&duel), 0);
        let mut exploded = false;
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            let mut things = duel.battle.projectiles().iter();
            exploded |= things.any(|thing| thing.name.starts_with("explosion"));
        }
        assert!(exploded);
        assert!(bomb(&duel).is_none());
    }
}

#[test]
fn a_robot_that_comes_near_its_bomb_takes_it_back() {
    for library in libraries() {
        let mut duel = duel(library);
        throw(&mut duel);
        let mut ticks = 0;
        while bomb(&duel).is_some() && ticks < LONGEST_TICKS {
            let way = bomb(&duel).expect("a bomb").position - duel.state(duel.fighter).position;
            let stick = Vec2::new(way.x, way.z).normalize_or_zero();
            duel.run(1, |_| UnitCommand {
                stick,
                ..UnitCommand::default()
            });
            ticks += 1;
        }
        assert!(ticks < LONGEST_TICKS);
        assert_eq!(bombs_left(&duel), 1);
        let mut things = duel.battle.projectiles().iter();
        assert!(!things.any(|thing| thing.name.starts_with("explosion")));
    }
}

#[test]
fn a_robot_that_is_beaten_drops_its_bomb() {
    for library in libraries() {
        let mut ground = battle(library);
        let mut spawner = Spawner::new(library);
        let mut unit = |name: &str| spawner.spawn(&mut ground, &name.parse().expect("a valid name"));
        let (shooter, robot) = (unit(SHOOTER), unit(ROBOT));
        let mut duel = Duel::against(ground, shooter, robot, FAR);
        let has_dropped = |duel: &Duel| {
            duel.battle
                .projectiles()
                .iter()
                .any(|shot| shot.name == "dropped")
        };
        let mut ticks = 0;
        while duel.state(duel.victim).health > 0.0 && ticks < FIGHT_TICKS {
            assert!(!has_dropped(&duel));
            duel.run(1, |_| UnitCommand {
                attack: ticks % TICKS_BETWEEN_SHOTS == 0,
                ..UnitCommand::default()
            });
            ticks += 1;
        }
        assert!(ticks < FIGHT_TICKS);
        duel.run(2, |_| UnitCommand::default());
        assert!(has_dropped(&duel));
    }
}
