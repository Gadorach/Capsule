//! The blades of the knights go through everything they meet.

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::Vec3;

use crate::support::{Spawner, battle, libraries};

/// Knight whose sword is long.
const KNIGHT: &str = "pl0200";
/// Where its two targets are from it.
const TARGETS: [Vec3; 2] = [Vec3::new(0.0, 0.0, 160.0), Vec3::new(0.0, 0.0, 300.0)];
const LANDING_TICKS: u32 = 120;
/// Longer than a strike lasts.
const LONGEST_STRIKE: u32 = 90;

/// A knight before two borgs that stand one behind the other.
fn scene(library: &ContentLibrary) -> (Battle, UnitId, Vec<UnitId>) {
    let mut battle = battle(library);
    let id = KNIGHT.parse().expect("a valid name");
    let knight = Spawner::new(library).spawn(&mut battle, &id);
    let targets = TARGETS.map(|place| {
        let mut target = knight.clone();
        target.team = 1;
        target.position += place;
        target
    });
    let knight = battle.spawn(knight).expect("a borg that starts");
    let targets = targets.map(|target| battle.spawn(target).expect("a borg that starts"));
    for _ in 0..LANDING_TICKS {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
    (battle, knight, targets.into())
}

#[test]
fn a_blade_strikes_everything_it_goes_through_in_the_same_tick() {
    for library in libraries() {
        let (mut battle, knight, targets) = scene(library);
        let struck = (0..LONGEST_STRIKE).find_map(|tick| {
            let command = |unit| UnitCommand {
                attack: unit == knight && tick == 0,
                ..UnitCommand::default()
            };
            battle.advance(command).expect("no script fails");
            let victims = battle.hits().iter().filter_map(|hit| hit.victim);
            Some(victims.collect::<Vec<_>>()).filter(|victims| !victims.is_empty())
        });
        let mut struck = struck.expect("the blade strikes something");
        struck.sort_unstable();
        assert_eq!(struck, targets);
    }
}
