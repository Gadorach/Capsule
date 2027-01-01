//! The borgs shoot, strike, fall, are defeated and come back.

use std::collections::BTreeSet;

use capsule_content::definition::borg::combat::ReactionStyle;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{Battle, UnitThreads};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec3;
use rayon::prelude::*;

use crate::attacks::attack_actions;
use crate::duel::{Duel, attack_every};
use crate::movement::COMBAT_STANCES;
use crate::support::{Spawner, battle, libraries};

/// Borg whose attacks are the ones of the original.
const NINJA: &str = "pl0000";
/// Actions of the few borgs that do not fall when they are hit in the air, which have a test of their own.
const IN_AIR: [(ReactionStyle, &str); 2] = [
    (ReactionStyle::Rolling, "tumble"),
    (ReactionStyle::Floating, "air_flinch"),
];
/// Actions of the units that a hit gives hit points to, that a beam lifts, that slide off an edge, that ice holds and that get up as few borgs do, each of which has a test of its own.
const TRIED_ELSEWHERE: [&str; 6] = ["healed", "lifted", "slip", "iced", "drift", "turn_up"];
/// Borgs in the same battle, and in each of its lines.
const GROUP: usize = 12;
const ROW: usize = 4;
/// The best way of playing, which attacks the most often.
const BEST_SKILL: u32 = 15;
/// Distances between the borgs at the start: they strike when they are close, and shoot when they are far.
const GAPS: [f32; 2] = [260.0, 420.0];

fn ninja_duel(library: &ContentLibrary, distance: f32) -> Duel {
    Duel::new(library, &NINJA.parse().expect("a valid name"), distance)
}

#[test]
fn the_ninja_shoots_a_distant_target() {
    for library in libraries() {
        let mut duel = ninja_duel(library, 1500.0);
        let health = duel.state(duel.victim).health;
        let ammunition = duel.state(duel.fighter).ammunition["shot"].count;
        duel.run(10, attack_every(60));
        assert_eq!(duel.state(duel.fighter).body.role.as_str(), "shot");
        assert!(!duel.battle.projectiles().is_empty());
        assert_eq!(duel.state(duel.fighter).ammunition["shot"].count, ammunition - 1);
        duel.run(110, |_| UnitCommand::default());
        assert!(duel.state(duel.victim).health < health);
        assert!(duel.battle.projectiles().is_empty());
    }
}

#[test]
fn a_special_attack_takes_one_ammunition() {
    /// Time in which the attack is over, and nothing comes back.
    const ATTACK_TICKS: u32 = 120;
    /// Longest time a special attack takes to be ready.
    const LOADING_TICKS: u32 = 1800;
    for library in libraries() {
        for borg in ["pl050b", "pl0517", "pl0804", "pl080c"] {
            let id = borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, 3000.0);
            duel.run(LOADING_TICKS, |_| UnitCommand::default());
            let count = |duel: &Duel| duel.state(duel.fighter).ammunition["special"].count;
            let loaded = count(&duel);
            duel.run(ATTACK_TICKS, |tick| UnitCommand {
                special: tick == 0,
                ..UnitCommand::default()
            });
            assert_eq!((count(&duel) + 1, loaded > 0), (loaded, true), "{borg}");
        }
    }
}

#[test]
fn the_ninja_strikes_until_its_target_is_defeated_and_comes_back() {
    for library in libraries() {
        let mut duel = ninja_duel(library, 200.0);
        let energy = duel.battle.teams()[&1].energy;
        let health = duel.state(duel.victim).health;
        duel.run(60, attack_every(20));
        assert!(duel.state(duel.victim).health < health);
        duel.run(3000, attack_every(20));
        for action in ["flinch", "knockdown", "downed", "get_up"] {
            assert!(
                duel.victim_actions.contains(action),
                "{action} is not in {:?}",
                duel.victim_actions
            );
        }
        assert!(duel.battle.teams()[&1].energy < energy);
        assert!(duel.battle.teams()[&0].energy >= energy);
    }
}

#[test]
fn the_attack_of_the_ninja_depends_on_what_it_does() {
    const HIGHEST_TICKS: u32 = 200;
    let jump = |held: u32| {
        move |tick: u32| UnitCommand {
            jump: tick < held,
            ..UnitCommand::default()
        }
    };
    let attack = |_| UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        let mut duel = ninja_duel(library, 200.0);
        duel.run(1, jump(1));
        for _ in 0..HIGHEST_TICKS {
            if duel.state(duel.fighter).body.stance == "landing" {
                break;
            }
            duel.run(1, jump(0));
        }
        duel.run(1, attack);
        assert_eq!(duel.state(duel.fighter).body.role.as_str(), "near_landing");

        let mut duel = ninja_duel(library, 200.0);
        duel.run(12, jump(12));
        duel.run(1, attack);
        assert_eq!(duel.state(duel.fighter).body.role.as_str(), "near_in_air");

        let mut duel = ninja_duel(library, 1500.0);
        duel.run(12, jump(12));
        duel.run(1, attack);
        let upper = duel.state(duel.fighter).upper.as_ref();
        assert_eq!(upper.map(|upper| upper.role.as_str()), Some("shot_in_air"));
    }
}

#[test]
fn two_borgs_do_not_stay_in_each_other() {
    for library in libraries() {
        let duel = ninja_duel(library, 5.0);
        let (first, second) = (duel.state(duel.fighter), duel.state(duel.victim));
        let gap = first.position.distance(second.position);
        assert!(gap > 30.0, "{gap}");
    }
}

#[test]
fn the_ninjas_dive_on_a_target_under_them() {
    const LONGEST_DIVE: u32 = 200;
    /// Ticks after which a ninja is higher over its target than it is far from it.
    const CLIMB_TICKS: u32 = 24;
    for library in libraries() {
        for name in ["pl0000", "pl0008", "pl000c"] {
            let mut duel = Duel::new(library, &name.parse().expect("a valid name"), 90.0);
            duel.run(CLIMB_TICKS, |_| UnitCommand {
                jump: true,
                ..UnitCommand::default()
            });
            duel.run(1, attack_every(1));
            assert_eq!(duel.state(duel.fighter).body.role.as_str(), "lunge", "{name}");
            let lands = (0..LONGEST_DIVE).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                let state = duel.state(duel.fighter);
                state.body.role == "lunge" && state.grounded
            });
            assert!(lands, "{name}: {:?}", duel.state(duel.fighter).body);
        }
    }
}

/// Whether a borg that every hit moves starts an action when it falls next to a ninja that falls too and attacks it.
fn starts_in_the_air(library: &ContentLibrary, id: &DefinitionId, action: &str) -> bool {
    const TICKS: u32 = 240;
    const SHOT_PERIOD: u32 = 10;
    const HEIGHT: f32 = 900.0;
    const GAPS: [f32; 5] = [150.0, 200.0, 250.0, 300.0, 400.0];
    GAPS.into_iter().any(|gap| {
        let mut battle = battle(library);
        let mut spawner = Spawner::new(library);
        let mut shooter = spawner.spawn(&mut battle, &NINJA.parse().expect("a valid name"));
        shooter.position += Vec3::Y * HEIGHT;
        let mut frail = library.borgs[id].clone();
        frail.resilience.poise = 1.0;
        let mut victim = spawner.spawn_borg(&battle, id, frail);
        victim.team = 1;
        victim.position += Vec3::new(0.0, HEIGHT, gap);
        let shooter = battle.spawn(shooter).expect("a borg that starts");
        let victim = battle.spawn(victim).expect("a borg that starts");
        (0..TICKS).any(|tick| {
            let command = |unit| UnitCommand {
                attack: unit == shooter && tick % SHOT_PERIOD == 0,
                ..UnitCommand::default()
            };
            battle.advance(command).expect("no script fails");
            let victim = battle.unit(victim).expect("the unit").state();
            victim.body.action.as_str() == action
        })
    })
}

#[test]
fn some_borgs_roll_or_float_when_they_are_hit_in_the_air() {
    /// Borgs of each kind that are tried, as they do not all go through the shots.
    const TRIED: usize = 4;
    for library in libraries() {
        for (style, action) in IN_AIR {
            let borgs = library.borgs.iter().filter(|(_, borg)| {
                borg.resilience.reaction == style && borg.sequences.contains_key("flinch_0")
            });
            let mut tried = borgs.map(|(id, _)| id).take(TRIED);
            assert!(tried.any(|id| starts_in_the_air(library, id, action)), "{action}");
        }
    }
}

/// A battle of some borgs in two teams, all played by the machine.
fn melee(library: &ContentLibrary, gap: f32, group: &[&DefinitionId]) -> Battle {
    let mut spawner = Spawner::new(library);
    let (mind, _) = library.minds.first_key_value().expect("a mind");
    let mut battle = battle(library);
    for (index, id) in group.iter().enumerate() {
        let mut unit = spawner.spawn(&mut battle, id);
        let (column, line) = (index % ROW, index / ROW);
        unit.position += Vec3::new(
            column as f32 - ROW as f32 / 2.0,
            0.0,
            line as f32 - ROW as f32 / 2.0,
        ) * gap;
        unit.team = index % 2;
        unit.mind = Some(mind.clone());
        unit.orders.skill = BEST_SKILL;
        battle.spawn(unit).expect("a borg that starts");
    }
    battle
}

/// How the units of a battle end, and all they have done.
fn play(mut battle: Battle, ticks: u32) -> (Vec<UnitState>, BTreeSet<String>) {
    let mut actions = BTreeSet::new();
    for _ in 0..ticks {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
        for (_, unit) in battle.units() {
            let state = unit.state();
            actions.extend(
                std::iter::once(&state.body)
                    .chain(&state.upper)
                    .map(|layer| layer.action.to_string()),
            );
        }
    }
    let states = battle.units().map(|(_, unit)| unit.state().clone());
    (states.collect(), actions)
}

#[test]
fn every_borg_fights_and_the_same_battle_ends_the_same_way() {
    const TICKS: u32 = 900;
    for library in libraries() {
        let borgs: Vec<_> = library.borgs.keys().collect();
        let fight = |gap| -> Vec<_> {
            let groups = borgs.par_chunks(GROUP);
            groups
                .map(|group| play(melee(library, gap, group), TICKS))
                .collect()
        };
        let [near, far] = GAPS;
        // The first battles are fought twice.
        let (first, again, others) = (fight(near), fight(near), fight(far));
        for ((states, _), (same, _)) in first.iter().zip(&again) {
            assert_eq!(states, same);
        }
        let fights = || first.iter().chain(&others);
        for state in fights().flat_map(|(states, _)| states) {
            assert!(
                state.position.is_finite() && state.health.is_finite(),
                "{state:?}"
            );
        }
        let actions: BTreeSet<_> = fights().flat_map(|(_, actions)| actions).collect();
        let attacks = attack_actions(library.borgs.values());
        let unused: Vec<_> = library
            .actions
            .iter()
            .filter(|(_, action)| COMBAT_STANCES.contains(&action.stance.as_str()))
            .map(|(id, _)| id)
            .filter(|action| {
                IN_AIR.iter().all(|(_, rare)| action.as_str() != *rare)
                    && !TRIED_ELSEWHERE.contains(&action.as_str())
                    && !attacks.contains(action.as_str())
                    && !actions.contains(&action.to_string())
            })
            .collect();
        assert!(unused.is_empty(), "actions never used: {unused:?}");
    }
}

#[test]
fn the_threads_of_the_units_change_nothing() {
    const TICKS: u32 = 900;
    for library in libraries() {
        let borgs: Vec<_> = library.borgs.keys().take(GROUP).collect();
        let [one, several, paired] =
            [UnitThreads::One, UnitThreads::Several, UnitThreads::PairedAi].map(|threads| {
                let mut battle = melee(library, GAPS[0], &borgs);
                battle.set_threads(threads);
                play(battle, TICKS).0
            });
        assert_eq!(one, several);
        assert_eq!(one, paired);
    }
}
