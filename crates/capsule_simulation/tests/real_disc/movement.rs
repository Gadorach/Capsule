//! Every borg moves, and mods change how they do.

use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec2;

use crate::support::{WALK_TILT, battle, libraries, libraries_with, spawn};

const TICKS: u32 = 1080;
/// Tick from which these commands never jump, so that the borgs that stay in the air for long come down.
const LANDING_TICK: u32 = 720;
/// Stances of the actions a unit left alone never starts.
pub const COMBAT_STANCES: [&str; 5] = ["attacking", "shooting", "striking", "hurt", "down"];
/// Actions that these commands cannot start, or seldom do: after a hit, while a unit that hovers falls or stays where it is, instead of
/// the special attack of a borg with wings, in the middle of a strike, by the only borg that goes either way without turning, when two
/// borgs become one, and once the battle is over.
const RARE_ACTIONS: [&str; 20] = [
    "recover_start",
    "recover",
    "hover_rise",
    "hover_rise_again",
    "swoop_start",
    "long_swoop_start",
    "swoop",
    "swoop_end",
    "leap",
    "winged_dash_end",
    "jetpack_leap",
    "float_run_either_way",
    "leave_field",
    "fuse",
    "fuse_in_silence",
    "show_fusion",
    "show_fusion_with_strike",
    "watch_fusion",
    "watch_fusion_with_strike",
    "victory",
];

/// Commands that go through every action: running, pushes in every direction, short and long jumps.
fn command(tick: u32) -> UnitCommand {
    let turn = (tick / 90) as f32 * 45.0;
    let direction = Heading::from_degrees(turn).vector();
    let phase = tick % 90;
    let tilt = if tick % 360 < 180 { 1.0 } else { WALK_TILT };
    UnitCommand {
        stick: match phase {
            0..5 | 10..40 | 50..55 | 60..80 => Vec2::new(direction.x, direction.z) * tilt,
            _ => Vec2::ZERO,
        },
        view: Heading::from_degrees(tick as f32 / 4.0),
        jump: tick < LANDING_TICK && (matches!(phase, 20..24 | 30..60) && tick % 180 < 90 || phase == 45),
        ..UnitCommand::default()
    }
}

fn play(battle: &mut Battle) -> (Vec<UnitState>, BTreeSet<String>) {
    let mut actions = BTreeSet::new();
    for tick in 0..TICKS {
        battle.advance(|_| command(tick)).expect("no script fails");
        actions.extend(
            battle
                .units()
                .map(|(_, unit)| unit.state().body.action.to_string()),
        );
    }
    let states = battle.units().map(|(_, unit)| unit.state().clone()).collect();
    (states, actions)
}

#[test]
fn every_borg_moves_and_the_same_inputs_give_the_same_battle() {
    for library in libraries() {
        let mut first = battle(library);
        for id in library.borgs.keys() {
            let spawn = spawn(library, &mut first, id);
            first.spawn(spawn).expect("a borg that starts");
        }
        let mut second = battle(library);
        for id in library.borgs.keys() {
            spawn(library, &mut second, id);
        }
        for (_, unit) in first.units() {
            second.spawn(unit.spawn().clone()).expect("a borg that starts");
        }
        let ((states, actions), (same_states, _)) = std::thread::scope(|scope| {
            let second = scope.spawn(|| play(&mut second));
            (play(&mut first), second.join().expect("no panic"))
        });
        assert_eq!(states, same_states);
        for state in &states {
            assert!(state.position.is_finite(), "{state:?}");
        }
        let unused: Vec<_> = library
            .actions
            .iter()
            .filter(|(_, action)| !COMBAT_STANCES.contains(&action.stance.as_str()))
            .map(|(id, _)| id)
            .filter(|action| !RARE_ACTIONS.contains(&action.as_str()) && !actions.contains(action.as_str()))
            .collect();
        assert!(unused.is_empty(), "actions never used: {unused:?}");
    }
}

#[test]
fn a_held_jump_goes_higher_than_a_short_one() {
    let id: DefinitionId = "pl0000".parse().expect("a valid name");
    for library in libraries() {
        let highest = |held: u32| {
            let mut battle = battle(library);
            let unit = spawn(library, &mut battle, &id);
            let unit = battle.spawn(unit).expect("a borg that starts");
            let height = |battle: &Battle| battle.unit(unit).expect("the unit").state().position.y;
            let run = |battle: &mut Battle, ticks: u32, jump: bool| {
                let mut highest = f32::MIN;
                for _ in 0..ticks {
                    battle
                        .advance(|_| UnitCommand {
                            jump,
                            ..UnitCommand::default()
                        })
                        .expect("no script fails");
                    highest = highest.max(height(battle));
                }
                highest
            };
            run(&mut battle, 120, false);
            let floor = height(&battle);
            assert!(battle.unit(unit).expect("the unit").state().grounded);
            let highest = run(&mut battle, held, true).max(run(&mut battle, 120, false));
            highest - floor
        };
        let (short, long) = (highest(1), highest(60));
        assert!(short > 50.0 && long > short, "{short} and {long}");
    }
}

#[test]
fn the_example_mod_makes_its_borg_jump_higher_than_its_model() {
    let highest = |library: &ContentLibrary, id: &str| {
        let mut battle = battle(library);
        let id = id.parse().expect("a valid name");
        let spawn = spawn(library, &mut battle, &id);
        let unit = battle.spawn(spawn).expect("a borg that starts");
        let mut highest = f32::MIN;
        for tick in 0..TICKS {
            let command = UnitCommand {
                jump: tick >= TICKS / 2 && tick % 30 < 10,
                ..UnitCommand::default()
            };
            battle.advance(|_| command).expect("no script fails");
            highest = highest.max(battle.unit(unit).expect("the unit").state().position.y);
        }
        highest
    };
    for library in &libraries_with("examples/mods") {
        let (model, changed) = (highest(library, "pl0000"), highest(library, "moon_ninja"));
        assert!(changed > model, "{changed} and {model}");
    }
}
