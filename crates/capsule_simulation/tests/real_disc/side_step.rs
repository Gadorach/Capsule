//! Quick steps on the ground.

use capsule_content::definition::common::DefinitionId;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;
use rayon::prelude::*;

use crate::duel::Duel;
use crate::support::{WALK_TILT, libraries};

const BORG: &str = "pl0600";
const DISTANCE: f32 = 600.0;
const STEP_TICKS: u32 = 12;
/// Distance at which the largest borgs cannot push each other.
const OUT_OF_TOUCH: f32 = 4000.0;
const LEAST_STEPPING_BORGS: usize = 150;
/// Borgs that do not have wings, whose step still moves them once it is over.
const LEAST_LIVELY_STEPS: usize = 100;
/// Speed under which a unit does not seem to move.
const REST: f32 = 0.01;
/// Ticks enough for the longest step to end.
const LONG_TICKS: u32 = 120;

/// Pushes the stick at once, and holds it there.
pub(crate) fn push(stick: Vec2) -> UnitCommand {
    UnitCommand {
        stick,
        ..UnitCommand::default()
    }
}

#[test]
fn a_step_to_a_side_comes_closer_to_the_target_and_keeps_facing_it() {
    for library in libraries() {
        let id = BORG.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, DISTANCE);
        let start = duel.state(duel.fighter).clone();
        duel.run(STEP_TICKS, |_| push(Vec2::NEG_X));
        let state = duel.state(duel.fighter);
        assert_eq!(state.body.stance, "stepping", "{}", state.body.action);
        let movement = state.position - start.position;
        assert!(movement.x > 0.0 && movement.z > 0.0, "{movement}");
        assert!(state.facing.degrees().abs() < 45.0, "{}", state.facing.degrees());
    }
}

#[test]
fn a_step_keeps_its_pose_while_its_direction_is_held() {
    for library in libraries() {
        let id = BORG.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, DISTANCE);
        let states: Vec<_> = (0..LONG_TICKS)
            .map(|_| {
                duel.run(1, |_| push(Vec2::X));
                duel.state(duel.fighter).clone()
            })
            .collect();
        let of = |action: &str| {
            let states = states.iter().filter(|state| state.body.action == action);
            let moments = states.map(|state| (state.body.animation.frame(), state.speed));
            moments.collect::<Vec<_>>()
        };
        let step = library.borgs[&id].movement.dash.side;
        let held = of("dash_hold");
        assert_eq!(held.len() + 1, step.hold_ticks as usize);
        assert!(held.iter().all(|(frame, _)| *frame == held[0].0), "{held:?}");
        assert_eq!(held.last().map(|(_, speed)| *speed), Some(step.minimum_speed));
        let end = of("dash_end");
        assert!(end[0].1 < held[0].1);
        assert!(
            end.is_sorted_by(|(first, _), (second, _)| first < second),
            "{end:?}"
        );
        assert!(end.last().is_some_and(|(last, _)| *last > held[0].0));
    }
}

#[test]
fn a_step_goes_on_as_fast_as_its_clip_until_the_feet_of_the_borg_rest() {
    for library in libraries() {
        let speeds = |id: &DefinitionId| {
            let mut duel = Duel::new(library, id, OUT_OF_TOUCH);
            let mut speeds = Vec::new();
            for _ in 0..LONG_TICKS {
                duel.run(1, |_| push(Vec2::X));
                let state = duel.state(duel.fighter);
                match state.body.action.as_str() {
                    "dash_end" => speeds.push(state.speed),
                    _ if !speeds.is_empty() => break,
                    _ => {}
                }
            }
            speeds
        };
        let ninja = speeds(&"pl0000".parse().expect("a valid name"));
        let going = ninja.iter().take_while(|speed| **speed > 0.0).count();
        assert_eq!(going, 9, "{ninja:?}");
        let is_steady = |speed: &f32| (speed - ninja[1]).abs() < 0.01;
        assert!(
            ninja[0] > ninja[1] && ninja[1..going].iter().all(is_steady),
            "{ninja:?}"
        );

        let borgs: Vec<_> = library.borgs.keys().collect();
        let stepping = borgs.into_par_iter().filter(|id| {
            let speeds = speeds(id);
            let starts_again = |pair: &[f32]| pair[0] < REST && pair[1] > REST;
            let own = speeds.get(1..).unwrap_or_default();
            assert!(!own.windows(2).any(starts_again), "{id}: {speeds:?}");
            own.first().is_some_and(|speed| *speed > REST)
        });
        let stepping = stepping.count();
        assert!(stepping > LEAST_LIVELY_STEPS, "{stepping}");
    }
}

#[test]
fn a_slow_tilt_walks_and_a_push_let_go_at_once_steps() {
    for library in libraries() {
        let id = BORG.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, DISTANCE);
        duel.run(STEP_TICKS, |_| push(Vec2::X * WALK_TILT));
        assert_eq!(duel.state(duel.fighter).body.stance, "running");

        let mut duel = Duel::new(library, &id, DISTANCE);
        duel.run(STEP_TICKS, |tick| {
            push(if tick == 0 { Vec2::X } else { Vec2::ZERO })
        });
        assert_eq!(duel.state(duel.fighter).body.stance, "stepping");
    }
}

#[test]
fn the_step_of_every_borg_ends_and_lets_it_stand() {
    for library in libraries() {
        let steps = |id: &DefinitionId| {
            let mut duel = Duel::new(library, id, OUT_OF_TOUCH);
            duel.run(STEP_TICKS, |_| push(Vec2::Y));
            if duel.state(duel.fighter).body.stance != "stepping" {
                return false;
            }
            duel.run(LONG_TICKS, |_| UnitCommand::default());
            let state = duel.state(duel.fighter);
            assert_eq!(state.body.stance, "standing", "{id}: {}", state.body.action);
            true
        };
        let borgs: Vec<_> = library.borgs.keys().collect();
        let stepping = borgs.into_par_iter().filter(|id| steps(id)).count();
        assert!(stepping > LEAST_STEPPING_BORGS, "{stepping}");
    }
}
