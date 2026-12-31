//! Jumps that cut a strike short.

use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::Duel;
use crate::side_step::push;
use crate::support::{WALK_TILT, libraries};

const BORG: &str = "pl0600";
const DISTANCE: f32 = 600.0;
/// Tick at which the unit is in its quick step.
const STEP_TICK: u32 = 10;
/// Ticks enough for the longest strike to end.
const STRIKE_TICKS: u32 = 120;
const PRESS_PERIOD: u32 = 4;
/// Borgs that are too heavy to jump at once.
const HEAVY_BORGS: [&str; 2] = ["pl0500", "pl0504"];
/// Distance at which two of them do not push each other.
const HEAVY_DISTANCE: f32 = 3000.0;
/// Ticks enough for a heavy borg to walk.
const WALK_TICKS: u32 = 120;
/// Ticks enough for it to end its step and to leave the ground.
const HEAVY_JUMP_TICKS: u32 = 240;

/// Strikes at once or from a quick step, then asks for a jump again and again.
/// It returns the actions of the unit, with whether its target was hurt.
fn strike_and_jump(duel: &mut Duel, steps: bool) -> Vec<(String, bool)> {
    let health = duel.state(duel.victim).health;
    (0..STRIKE_TICKS)
        .map(|tick| {
            let command = UnitCommand {
                attack: tick == STEP_TICK,
                jump: tick > STEP_TICK && tick % PRESS_PERIOD == 0,
                ..if steps {
                    push(Vec2::Y)
                } else {
                    UnitCommand::default()
                }
            };
            duel.run(1, |_| command);
            let action = duel.state(duel.fighter).body.action.to_string();
            (action, duel.state(duel.victim).health < health)
        })
        .collect()
}

#[test]
fn a_jump_takes_the_place_of_the_strikes_that_let_it_once_they_have_touched() {
    for library in libraries() {
        let id = BORG.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, DISTANCE);
        let moments = strike_and_jump(&mut duel, true);
        assert!(moments.iter().any(|(action, _)| action == "near_combo"));
        let leap = moments.iter().find(|(action, _)| action == "jetpack_leap");
        assert!(leap.is_some_and(|(_, has_touched)| *has_touched), "{moments:?}");

        let mut duel = Duel::new(library, &id, DISTANCE);
        let moments = strike_and_jump(&mut duel, false);
        assert!(moments.iter().any(|(_, has_touched)| *has_touched));
        assert!(
            moments.iter().all(|(action, _)| action != "jetpack_leap"),
            "{moments:?}"
        );
    }
}

/// Walks ahead, then asks for a jump for a number of ticks, and returns the actions one after the other.
fn walk_and_jump(duel: &mut Duel, jump_ticks: u32) -> Vec<String> {
    let mut actions = Vec::new();
    for tick in 0..WALK_TICKS + HEAVY_JUMP_TICKS {
        let command = UnitCommand {
            stick: if tick < WALK_TICKS {
                Vec2::Y * WALK_TILT
            } else {
                Vec2::ZERO
            },
            jump: (WALK_TICKS..WALK_TICKS + jump_ticks).contains(&tick),
            ..UnitCommand::default()
        };
        duel.run(1, |_| command);
        let action = duel.state(duel.fighter).body.action.to_string();
        if actions.last() != Some(&action) {
            actions.push(action);
        }
    }
    actions
}

#[test]
fn a_heavy_borg_ends_its_step_before_it_jumps_if_the_jump_is_still_wanted() {
    for library in libraries() {
        for borg in HEAVY_BORGS {
            let id = borg.parse().expect("a valid name");
            for (jump_ticks, next) in [(HEAVY_JUMP_TICKS, "jetpack"), (1, "idle")] {
                let actions = walk_and_jump(&mut Duel::new(library, &id, HEAVY_DISTANCE), jump_ticks);
                let prepares = actions.iter().position(|action| action == "prepare_heavy_jump");
                let after = prepares.and_then(|prepares| actions.get(prepares + 1));
                assert_eq!(after.map(String::as_str), Some(next), "{borg}: {actions:?}");
            }
        }
    }
}
