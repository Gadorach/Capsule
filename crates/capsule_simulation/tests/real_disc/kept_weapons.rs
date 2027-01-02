//! What the girls keep in their hands, and the limbs of the robots that become tanks.

use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitPose;
use glam::Vec2;

use crate::carried_parts::{attack, change, close_duel, duel, size, special, states_after};
use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

/// A borg that shoots.
const SHOOTER: &str = "pl0406";
/// Ticks enough for one attack.
const ATTACK_TICKS: u32 = 120;

#[test]
fn native_attachments_match_the_script_during_attacks_and_recovery() {
    for library in libraries() {
        for borg in [
            "pl0300",
            "pl030b",
            "pl0301",
            "pl020a",
            "pl0003",
            "pl0615",
            "pl0305",
            "pl0309",
            "pl030a",
            "pl0e02",
            "pl080a_as_pl080b",
        ] {
            let [mut scripted, mut native] =
                Duel::scripted_and_native(library, &borg.parse().unwrap(), 1600.);
            for tick in 0..360 {
                let command = |_| UnitCommand {
                    special: if borg == "pl0003" {
                        tick < 160
                    } else {
                        matches!(tick, 0 | 7 | 205)
                    },
                    attack: (170..190).contains(&tick) || tick == 285,
                    stick: if (145..230).contains(&tick) {
                        Vec2::X
                    } else {
                        Vec2::ZERO
                    },
                    jump: (255..274).contains(&tick),
                    ..Default::default()
                };
                scripted.run(1, command);
                native.run(1, command);
                assert_eq!(
                    scripted.state(scripted.fighter),
                    native.state(native.fighter),
                    "{borg} tick {tick}"
                );
                assert_eq!(
                    scripted.battle.digest(),
                    native.battle.digest(),
                    "{borg} tick {tick}"
                );
            }
        }
    }
}

/// How many times the fighter shows a part of the model.
fn count(duel: &Duel, part: usize) -> usize {
    let fighter = duel.battle.unit(duel.fighter).expect("the fighter");
    let UnitPose { pose, held_parts, .. } = fighter.pose();
    let copies = pose.copies().iter().map(|copy| copy.part);
    held_parts
        .iter()
        .copied()
        .chain(copies)
        .filter(|&shown| shown == part)
        .count()
}

/// Whether each part of the model is somewhere at each tick once the fighter has been asked something in the first one.
fn shown<const COUNT: usize>(
    duel: &mut Duel,
    command: UnitCommand,
    parts: [usize; COUNT],
) -> Vec<[bool; COUNT]> {
    let ticks = (0..ATTACK_TICKS).map(|tick| {
        duel.run(1, |_| {
            if tick == 0 {
                command
            } else {
                UnitCommand::default()
            }
        });
        parts.map(|part| count(duel, part) > 0)
    });
    ticks.collect()
}

#[test]
fn a_girl_has_her_gun_in_her_hand_until_she_draws_her_sword() {
    /// Her gun, her sword in her hand and her sword at her hip.
    const PARTS: [usize; 3] = [9, 12, 14];
    for library in libraries() {
        for borg in ["pl0300", "pl030b"] {
            let mut duel = close_duel(library, borg);
            let resting = shown(&mut duel, UnitCommand::default(), PARTS);
            assert_eq!(resting.last(), Some(&[true, false, true]), "{borg}");
            let striking = shown(&mut duel, attack(), PARTS);
            assert!(striking.contains(&[false, true, false]), "{borg}");
            assert_eq!(
                striking.last(),
                Some(&[false, true, false]),
                "{borg} keeps her sword"
            );
        }
    }
}

#[test]
fn a_girl_loads_a_missile_that_springs_out_then_leaves() {
    for library in libraries() {
        for borg in ["pl0300", "pl030b"] {
            let states = states_after(&mut duel(library, borg), special());
            let sizes: Vec<_> = states.iter().map(|state| size(state, "missile")).collect();
            let largest = sizes.iter().copied().fold(0.0, f32::max);
            assert!(largest > 1.4, "{borg} {largest}");
            let after = sizes
                .iter()
                .skip_while(|size| **size < 1.0)
                .skip_while(|size| **size > 0.0);
            assert!(after.count() > 0, "{borg} keeps its missile");
        }
    }
}

#[test]
fn a_girl_with_a_cannon_sheathes_her_sword_as_she_takes_it() {
    /// Joints of her hand and of her back.
    const PLACES: [usize; 2] = [7, 3];
    for library in libraries() {
        let mut duel = close_duel(library, "pl0304");
        let striking = states_after(&mut duel, attack());
        let places: Vec<_> = striking
            .iter()
            .filter_map(|state| change(state, "sword").joint)
            .collect();
        assert!(PLACES.iter().all(|place| places.contains(place)), "{places:?}");
        let aiming = shown(&mut duel, special(), [9, 10]);
        assert!(aiming.contains(&[false, true]), "{aiming:?}");
    }
}

#[test]
fn a_spinner_leaves_the_hand_to_strike_and_comes_back() {
    /// How far it goes.
    const REACH: f32 = -90.0;
    for library in libraries() {
        for borg in ["pl0302", "pl0307", "pl030d"] {
            let mut duel = close_duel(library, borg);
            let rest = duel
                .battle
                .unit(duel.fighter)
                .expect("the fighter")
                .profile()
                .borg
                .parts["spinner"]
                .translation[0];
            let states = states_after(&mut duel, attack());
            let places: Vec<_> = states
                .iter()
                .filter_map(|state| change(state, "spinner").translation)
                .collect();
            let farthest = places.iter().map(|place| place.x).fold(0.0, f32::min);
            assert!(farthest < REACH, "{borg} {farthest}");
            assert!(
                places.last().is_some_and(|place| (place.x - rest).abs() < 1.0),
                "{borg}"
            );
        }
        let states = states_after(&mut close_duel(library, "pl0302"), attack());
        let turns = states
            .iter()
            .filter_map(|state| change(state, "spinner_blade").rotation);
        assert!(turns.map(|rotation| rotation.y).fold(0.0, f32::min) < -180.0);
    }
}

#[test]
fn a_sabre_springs_out_of_the_hand_that_strikes_only() {
    for library in libraries() {
        for borg in ["pl0305", "pl0309", "pl030a"] {
            let states = states_after(&mut close_duel(library, borg), attack());
            let sizes: Vec<_> = states.iter().map(|state| size(state, "sabre")).collect();
            let largest = sizes.iter().copied().fold(0.0, f32::max);
            assert_eq!(sizes[0], 0.0, "{borg}");
            assert!(largest > 1.3, "{borg} {largest}");
            assert!(sizes.last().is_some_and(|size| *size < 0.1), "{borg}");
            if borg == "pl0309" {
                assert!(states.iter().all(|state| size(state, "second_sabre") == 0.0));
            }
        }
    }
}

#[test]
fn a_robot_has_its_four_limbs_and_rolls_on_them_as_a_tank() {
    /// Part of the model of its limbs.
    const LIMB: usize = 7;
    for library in libraries() {
        for borg in ["pl0613", "pl0627", "pl0613_as_pl0614", "pl0628"] {
            let mut duel = duel(library, borg);
            duel.run(1, |_| UnitCommand::default());
            assert_eq!(count(&duel, LIMB), 4, "{borg}");
        }
        for borg in ["pl0613_as_pl0614", "pl0628"] {
            let mut duel = duel(library, borg);
            let turn = |duel: &Duel| {
                change(duel.state(duel.fighter), "left_fist")
                    .rotation
                    .map(|turn| turn.x)
            };
            duel.run(30, |_| UnitCommand::default());
            let resting = turn(&duel);
            duel.run(30, |_| UnitCommand {
                stick: Vec2::Y,
                ..UnitCommand::default()
            });
            assert_ne!(turn(&duel), resting, "{borg}");
        }
    }
}

#[test]
fn the_limbs_of_a_tank_turn_apart_once_it_is_thrown_then_faster_as_it_lies() {
    const TANK: &str = "pl0628";
    /// Distance between the borgs, and ticks enough for a shot to throw the tank and for it to lie.
    const DISTANCE: f32 = 700.0;
    const TICKS: u32 = 400;
    for library in libraries() {
        let battle = battle(library);
        let mut spawner = Spawner::new(library);
        let [fighter, victim] = [SHOOTER, TANK].map(|name| {
            let id = name.parse().expect("a valid name");
            let mut borg = library.borgs[&id].clone();
            (borg.resilience.poise, borg.resilience.balance) = (1.0, 1.0);
            spawner.spawn_borg(&battle, &id, borg)
        });
        let mut duel = Duel::against(battle, fighter, victim, DISTANCE);
        let mut last = None;
        let mut turns = [Vec::new(), Vec::new()];
        for tick in 0..TICKS {
            let command = if tick == 0 {
                attack()
            } else {
                UnitCommand::default()
            };
            duel.run(1, |_| command);
            let state = duel.state(duel.victim);
            let angles = ["left_fist", "left_foot"]
                .map(|limb| change(state, limb).rotation.map_or(0.0, |turn| turn.x));
            if let Some(last) = last.replace(angles)
                && state.body.stance == "down"
            {
                for (limb, turns) in turns.iter_mut().enumerate() {
                    let turn: f32 = angles[limb] - last[limb];
                    turns.push((turn + 180.0).rem_euclid(360.0) - 180.0);
                }
            }
        }
        let [fist, foot] = turns;
        assert!(
            fist.iter()
                .zip(&foot)
                .all(|(fist, foot)| (fist + foot).abs() < 0.01),
            "{fist:?} {foot:?}"
        );
        assert!((foot[0] - 4.21875).abs() < 0.01, "{foot:?}");
        assert!((foot[55] - 25.3125).abs() < 0.01, "{foot:?}");
    }
}
