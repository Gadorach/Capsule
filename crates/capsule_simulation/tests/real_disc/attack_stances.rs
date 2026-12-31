//! The attacks of the borgs hurt their target from everything they can do before.

use capsule_simulation::input::UnitCommand;

use crate::attack_start::AttackStart;
use crate::attack_trial::AttackTrial;
use crate::duel::Duel;
use crate::support::libraries;

use AttackStart::{Airborne, Boosting, Landing, Running, Standing, Stepping};

/// Borgs, the distance they attack from, and what they do before.
const NEAR_ATTACKS: [(&str, f32, &[AttackStart]); 12] = [
    (
        "pl0400",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    ("pl0401", 450.0, &[Standing, Running, Stepping, Landing]),
    ("pl0402", 400.0, &[Standing, Running, Stepping, Landing, Airborne]),
    (
        "pl0403",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    (
        "pl0404",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    (
        "pl0405",
        400.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    (
        "pl0406",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    ("pl0407", 400.0, &[Standing, Running, Stepping, Landing, Airborne]),
    ("pl0408", 400.0, &[Standing, Running, Stepping, Landing, Airborne]),
    (
        "pl0409",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    (
        "pl040a",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
    (
        "pl040b",
        450.0,
        &[Standing, Running, Stepping, Landing, Airborne, Boosting],
    ),
];
/// Borgs that raise their arms to shoot, and the distance they shoot from.
const ARM_SHOTS: [(&str, f32); 4] = [
    ("pl0402", 1200.0),
    ("pl0405", 1200.0),
    ("pl0407", 1200.0),
    ("pl040c", 1200.0),
];
/// Borgs whose upper body throws again and again above legs that stand.
const THROWERS: [&str; 6] = ["pl0000", "pl0001", "pl0003", "pl0008", "pl000a", "pl000c"];
/// Distance they throw from.
const THROW_DISTANCE: f32 = 1200.0;
/// Ticks two throws take.
const TWO_THROWS: u32 = 60;

#[test]
fn the_near_attacks_reach_a_target_from_every_stance() {
    let attack = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for (borg, distance, starts) in NEAR_ATTACKS {
            for &start in starts {
                let trial = AttackTrial {
                    borg,
                    victim: borg,
                    distance,
                    start,
                    button: attack,
                };
                assert!(trial.run(library).damage > 0.0, "{borg} misses while {start:?}");
            }
        }
    }
}

#[test]
fn raised_arms_shoot_a_distant_target_while_the_legs_go_on() {
    for library in libraries() {
        for (borg, distance) in ARM_SHOTS {
            let actions = &library.borgs[&borg.parse().expect("a valid name")].actions;
            let is_special = actions
                .get("special")
                .is_some_and(|action| action.as_str() == "arm_shot");
            let button = UnitCommand {
                attack: !is_special,
                special: is_special,
                ..UnitCommand::default()
            };
            for start in [Standing, Running, Airborne] {
                let trial = AttackTrial {
                    borg,
                    victim: borg,
                    distance,
                    start,
                    button,
                };
                assert!(trial.run(library).damage > 0.0, "{borg} misses while {start:?}");
            }
        }
    }
}

#[test]
fn the_legs_keep_their_stance_while_the_upper_body_throws_again() {
    for library in libraries() {
        for borg in THROWERS {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), THROW_DISTANCE);
            let mut throws = Vec::new();
            let mut last_frame = 0.0;
            for _ in 0..TWO_THROWS {
                duel.run(1, |_| UnitCommand {
                    attack: true,
                    ..UnitCommand::default()
                });
                let body = &duel.state(duel.fighter).body;
                if !body.role.as_str().starts_with("shot") {
                    continue;
                }
                let legs = body.legs.as_ref().expect("legs that move alone");
                let frame = legs.animation.frame();
                assert!(frame >= last_frame, "{borg}: {last_frame} then {frame}");
                last_frame = frame;
                throws.extend(body.sequence.name.as_ref().map(ToString::to_string));
            }
            throws.dedup();
            assert_eq!(throws[..2], ["shot_0", "shot_1"], "{borg}");
        }
    }
}
