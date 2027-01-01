//! The attacks of G Red.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::{Duel, attack_every};
use crate::side_step::push;
use crate::support::{battle, libraries, spawn};

const SOLDIER: &str = "pl0615";
/// A borg too heavy to be thrown.
const HEAVY: &str = "pl0500";
/// Distance at which it strikes instead of shooting.
const NEAR: f32 = 200.0;
/// Distance it kicks from.
const FAR_KICK: f32 = 400.0;
/// Ticks it jumps for before it kicks.
const TAKE_OFF_TICKS: u32 = 20;
/// Longest time its strikes take.
const STRIKE_TICKS: u32 = 120;

fn duel(library: &ContentLibrary, distance: f32) -> Duel {
    Duel::new(library, &SOLDIER.parse().expect("a valid name"), distance)
}

/// Lets it act alone until its target loses health, and tells whether it does.
fn hurts(duel: &mut Duel) -> bool {
    let health = duel.state(duel.victim).health;
    (0..STRIKE_TICKS).any(|_| {
        duel.run(1, |_| UnitCommand::default());
        duel.state(duel.victim).health < health
    })
}

/// Lets a borg press its button at every other tick, and gives the sequences of its near attacks until they end.
fn strikes(duel: &mut Duel, jumps: bool) -> Vec<String> {
    let mut sequences: Vec<String> = Vec::new();
    for tick in 0..2 * STRIKE_TICKS {
        let attack = tick % 2 == 0;
        duel.run(1, |_| UnitCommand {
            attack,
            jump: jumps && !attack,
            ..UnitCommand::default()
        });
        let body = &duel.state(duel.fighter).body;
        if !body.role.as_str().starts_with("near") {
            break;
        }
        let name = body.sequence.name.iter().map(|name| name.as_str().to_owned());
        sequences.extend(
            name.filter(|name| sequences.last() != Some(name))
                .collect::<Vec<_>>(),
        );
    }
    sequences
}

/// Lets a borg cut its strike short with a jump after a step of a few ticks, and gives the sequences that follow.
fn strikes_after_leap(library: &ContentLibrary, [borg, victim]: [&str; 2], step_ticks: u32) -> Vec<String> {
    let mut battle = battle(library);
    let [fighter, victim] =
        [borg, victim].map(|id| spawn(library, &mut battle, &id.parse().expect("a valid name")));
    let mut duel = Duel::against(battle, fighter, victim, NEAR);
    duel.run(step_ticks, |_| push(Vec2::Y));
    strikes(&mut duel, true);
    assert_eq!(duel.state(duel.fighter).body.role.as_str(), "leap", "{borg}");
    strikes(&mut duel, false)
}

#[test]
fn each_of_its_kind_strikes_three_times_in_its_own_way() {
    let kind = [
        ("pl0615", ["near_0", "near_1", "near_2"], "near_0"),
        ("pl062a", ["near_13", "near_14", "near_15"], "near_13"),
        ("pl0629", ["near_25", "near_26", "near_27"], "near_30"),
    ];
    for library in libraries() {
        for (borg, expected, follower) in kind {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), NEAR);
            let chain = strikes(&mut duel, false);
            let (chain, next) = chain.split_at(expected.len());
            assert_eq!(chain, expected, "{borg}");
            // A button pressed as the last strike ends begins another chain at once, in the air for the one that rises.
            assert!(
                next.first().is_none_or(|name| name == follower),
                "{borg}: {next:?}"
            );
        }
    }
}

#[test]
fn ground_blasts_match_the_script_through_the_entire_wave() {
    use capsule_simulation::battle::{Battle, BattleRules};
    use std::sync::Arc;
    for library in libraries() {
        let mut rules = BattleRules::compile(library, library.rules.keys().next().unwrap()).unwrap();
        assert!(rules.optimize_unit_updates());
        let reference = battle(library);
        let native = Battle::new(Arc::new(rules), reference.arena().clone());
        let [mut reference, mut native] = [reference, native].map(|mut battle| {
            let fighter = spawn(library, &mut battle, &"pl062a".parse().unwrap());
            Duel::between(battle, fighter, NEAR)
        });
        let mut peak = 0;
        for tick in 0..240 {
            let command = |_| UnitCommand {
                attack: tick < 120 && tick % 2 == 0,
                ..Default::default()
            };
            reference.run(1, command);
            native.run(1, command);
            let shots = reference.battle.projectiles();
            let blasts = shots
                .iter()
                .filter(|p| p.name.starts_with("ground_blast"))
                .count();
            peak = peak.max(blasts);
            assert_eq!(
                reference.battle.digest(),
                native.battle.digest(),
                "wave tick {tick}"
            );
            for (a, b) in shots.iter().zip(native.battle.projectiles()) {
                assert_eq!(a.placement_between(1.), b.placement_between(1.));
            }
        }
        assert!(peak > 1, "Expected overlapping ground blasts, saw {peak}");
    }
}

#[test]
fn a_jump_out_of_a_strike_opens_a_chain_in_the_air() {
    // Among the strikes of the second one, only the one of its quick step lets a jump cut it short.
    // The first strike of the first and of the third one in the air falls short of a target that has just been thrown away,
    // which is why the last one fights something too heavy to be thrown.
    let kind = [
        (["pl0615"; 2], 0, ["near_7"].as_slice()),
        (["pl062a"; 2], 1, ["near_20", "near_21"].as_slice()),
        (["pl0629"; 2], 1, ["near_36"].as_slice()),
        (["pl0600", HEAVY], 1, ["near_7", "near_8"].as_slice()),
    ];
    for library in libraries() {
        for (borgs, step_ticks, expected) in kind {
            let chain = strikes_after_leap(library, borgs, step_ticks);
            assert!(
                expected.iter().eq(chain.iter().take(expected.len())),
                "{borgs:?}: {chain:?}"
            );
        }
    }
}

#[test]
fn the_chain_of_a_red_machine_goes_on_with_its_strike_of_the_air() {
    for library in libraries() {
        let chain = strikes_after_leap(library, ["pl0600", HEAVY], 1);
        assert!(
            chain.starts_with(&["near_7", "near_8", "near_9", "near_4"].map(str::to_owned)),
            "{chain:?}"
        );
    }
}

#[test]
fn its_kick_throws_it_back() {
    for library in libraries() {
        let mut duel = duel(library, FAR_KICK);
        duel.run(TAKE_OFF_TICKS, |_| UnitCommand {
            jump: true,
            ..UnitCommand::default()
        });
        assert_eq!(strikes(&mut duel, false), ["near_5", "near_6"]);
        let fighter = duel.state(duel.fighter);
        assert!(
            fighter.position.distance(duel.state(duel.victim).position) > NEAR,
            "{fighter:?}"
        );
    }
}

#[test]
fn it_strikes_once_when_nothing_is_pressed_again() {
    for library in libraries() {
        let mut duel = duel(library, NEAR);
        duel.run(1, attack_every(1));
        assert!(hurts(&mut duel));
        duel.run(STRIKE_TICKS, |_| UnitCommand::default());
        assert_eq!(duel.state(duel.fighter).body.action.as_str(), "idle");
    }
}

#[test]
fn it_takes_off_when_it_strikes_from_a_landing() {
    for library in libraries() {
        let mut duel = duel(library, NEAR);
        duel.run(1, |_| UnitCommand {
            jump: true,
            ..UnitCommand::default()
        });
        let lands = (0..STRIKE_TICKS).any(|_| {
            duel.run(1, |_| UnitCommand::default());
            duel.state(duel.fighter).body.stance == "landing"
        });
        assert!(lands);
        duel.run(1, attack_every(1));
        assert_eq!(duel.state(duel.fighter).body.action.as_str(), "near_rise");
        let floor = duel.state(duel.fighter).position.y;
        assert!(hurts(&mut duel));
        let rises = (0..STRIKE_TICKS).any(|_| {
            duel.run(1, |_| UnitCommand::default());
            duel.state(duel.fighter).position.y > floor + 200.0
        });
        assert!(rises, "{:?}", duel.state(duel.fighter));
    }
}

#[test]
fn its_shot_takes_one_ammunition_and_hurts() {
    for library in libraries() {
        let mut duel = duel(library, 1500.0);
        let ammunition = duel.state(duel.fighter).ammunition["shot"].count;
        duel.run(1, attack_every(1));
        assert!(hurts(&mut duel));
        assert_eq!(duel.state(duel.fighter).ammunition["shot"].count, ammunition - 1);
    }
}

#[test]
fn its_special_attack_rushes_at_a_distant_target_with_its_body_up_or_down() {
    for library in libraries() {
        let mut duel = duel(library, 1000.0);
        let start = duel.state(duel.fighter).position;
        duel.run(1, |_| UnitCommand {
            special: true,
            ..UnitCommand::default()
        });
        assert_eq!(duel.state(duel.fighter).body.action.as_str(), "special_rush");
        assert!(hurts(&mut duel));
        let fighter = duel.state(duel.fighter);
        assert!(fighter.position.distance(start) > 500.0, "{fighter:?}");
        assert!(fighter.position.y > start.y && fighter.tilt < 0.0, "{fighter:?}");
        duel.run(2 * STRIKE_TICKS, |_| UnitCommand::default());
        let fighter = duel.state(duel.fighter);
        assert_eq!(fighter.body.action.as_str(), "idle");
        assert!(fighter.tilt.abs() < 0.1, "{fighter:?}");
    }
}
