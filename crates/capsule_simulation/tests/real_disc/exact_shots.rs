//! What a shot does in the ticks that count: the one it leaves in, the one it strikes in, and the next one.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

/// Distance to the target, the one the first shots of the machines have been timed at in the original.
const DISTANCE: f32 = 1700.0;
/// Ticks between the press of a button and the first shot, for machines whose guns turn before they shoot.
const FIRST_SHOTS: [(&str, u32); 6] = [
    ("pl0c00", 13),
    ("pl0c01", 13),
    ("pl0c02", 12),
    ("pl0c05", 13),
    ("pl0d02", 18),
    ("pl0d03", 12),
];
/// Borg that throws its fists.
const THROWER: &str = "pl0613";
/// Borg whose special attack explodes.
const BOMBER: &str = "pl0000";
const EXPLOSION: &str = "explosion_0";
/// Ticks for which two shots are compared, which is less than they need to reach their target.
const COMPARED_TICKS: u32 = 12;
/// Longer than any borg takes to shoot.
const LONGEST_START: u32 = 120;
/// Longer than any shot takes to reach its target.
const LONGEST_SHOT: u32 = 240;

/// Speed of a shot that goes over a borg in a single tick.
const FAST: f32 = 400.0;
/// How far from what it touches a shot stops at most, which is less than what it covers in a tick.
const NEAR: f32 = 60.0;

fn attack() -> UnitCommand {
    UnitCommand {
        attack: true,
        ..UnitCommand::default()
    }
}

fn special() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

/// A borg that has been changed, in front of the same one that does nothing.
fn duel(library: &ContentLibrary, borg: &str, change: impl Fn(&mut BorgDefinition)) -> Duel {
    let battle = battle(library);
    let id = borg.parse().expect("a valid name");
    let mut changed = library.borgs[&id].clone();
    change(&mut changed);
    let fighter = Spawner::new(library).spawn_borg(&battle, &id, changed);
    let mut duel = Duel::between(battle, fighter, DISTANCE);
    duel.load();
    duel
}

/// Names of everything that has been shot and is still there.
fn shots(duel: &Duel) -> Vec<&str> {
    let shots = duel.battle.projectiles().iter();
    shots.map(|shot| shot.name.as_str()).collect()
}

/// Presses a button, and gives how many ticks later something leaves.
fn shoot(duel: &mut Duel, command: UnitCommand) -> Option<u32> {
    duel.run(1, |_| command);
    (1..=LONGEST_START).find(|&tick| {
        if tick > 1 {
            duel.run(1, |_| UnitCommand::default());
        }
        !shots(duel).is_empty()
    })
}

#[test]
fn a_machine_shoots_as_soon_as_its_gun_has_had_its_time_to_turn() {
    for library in libraries() {
        for (machine, ticks) in FIRST_SHOTS {
            let mut duel = duel(library, machine, |_| {});
            assert_eq!(shoot(&mut duel, attack()), Some(ticks), "{machine}");
        }
    }
}

#[test]
fn a_shot_that_moves_at_once_is_a_tick_ahead() {
    for library in libraries() {
        let [ahead, behind] = [true, false].map(|moves_at_once| {
            let mut duel = duel(library, THROWER, |borg| {
                let shots = borg.projectiles.values_mut();
                shots.for_each(|shot| shot.moves_at_once = moves_at_once);
            });
            shoot(&mut duel, attack()).expect("a shot");
            let mut places = Vec::new();
            for _ in 0..COMPARED_TICKS {
                places.push(duel.battle.projectiles()[0].position);
                duel.run(1, |_| UnitCommand::default());
            }
            places
        });
        for (place, late) in ahead.iter().zip(&behind[1..]) {
            assert!(place.abs_diff_eq(*late, 1.0), "{ahead:?} {behind:?}");
        }
    }
}

#[test]
fn what_a_shot_leaves_after_a_strike_appears_in_the_next_tick() {
    for library in libraries() {
        let mut duel = duel(library, BOMBER, |_| {});
        shoot(&mut duel, special()).expect("a shot");
        let mut struck = None;
        for tick in 0..LONGEST_SHOT {
            duel.run(1, |_| UnitCommand::default());
            if struck.is_none() && !duel.battle.hits().is_empty() {
                struck = Some(tick);
                assert!(!shots(&duel).contains(&EXPLOSION), "it only appears afterwards");
            }
            if shots(&duel).contains(&EXPLOSION) {
                assert_eq!(struck, Some(tick - 1));
                break;
            }
        }
        assert!(struck.is_some(), "the shot reaches its target");
        assert!(shots(&duel).contains(&EXPLOSION));
    }
}

#[test]
fn what_a_shot_leaves_at_the_end_of_its_time_appears_at_once() {
    for library in libraries() {
        let mut duel = duel(library, BOMBER, |borg| {
            let bomb = borg.projectiles.get_mut("special").expect("a bomb");
            bomb.lifetime = COMPARED_TICKS;
            bomb.ends_as = bomb.bursts_into.clone();
        });
        shoot(&mut duel, special()).expect("a shot");
        let end = (1..LONGEST_SHOT).find(|_| {
            duel.run(1, |_| UnitCommand::default());
            shots(&duel).contains(&EXPLOSION)
        });
        // The tick it leaves in is the first of them.
        assert_eq!(end, Some(COMPARED_TICKS - 1));
    }
}

#[test]
fn a_fast_shot_goes_no_farther_than_what_it_touches() {
    for library in libraries() {
        let mut duel = duel(library, BOMBER, |borg| {
            borg.projectiles.get_mut("special").expect("a bomb").speed = FAST;
        });
        shoot(&mut duel, special()).expect("a shot");
        let contact = (0..LONGEST_SHOT).find_map(|_| {
            duel.run(1, |_| UnitCommand::default());
            duel.battle.hits().first().map(|hit| hit.contact)
        });
        let contact = contact.expect("the shot reaches its target");
        duel.run(1, |_| UnitCommand::default());
        let shots = duel.battle.projectiles().iter();
        let explosion = shots.into_iter().find(|shot| shot.name == EXPLOSION);
        let distance = explosion.expect("an explosion").position.distance(contact);
        assert!(distance < NEAR, "{distance}");
    }
}
