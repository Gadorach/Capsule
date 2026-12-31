//! What the units play as they move goes with what they do, and tells them how they fly.

use std::ops::Range;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec2;

use crate::duel::Duel;
use crate::side_step::push;
use crate::support::{WALK_TILT, libraries};

/// Distance the shots leave from.
const FAR: f32 = 1500.0;
/// Tick at which a unit that is pushed is in its quick step.
const STEP_TICKS: u32 = 6;
/// Longer than any of these jumps and boosts.
const FLIGHT_TICKS: u32 = 400;
/// Tick at which the button of these jumps is let go.
const HELD_TICKS: u32 = 12;
/// Tick of the second press or push of these flights.
const SECOND_TICK: u32 = 20;
/// Tick at which it has fallen for long enough to jump again.
const LATE_TICK: u32 = 30;
/// Tick at which two jumps one after the other have brought a unit high.
const CLIMB_TICKS: u32 = 50;

fn duel(library: &ContentLibrary, borg: &str) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), FAR)
}

/// What a unit does at each tick.
fn states(duel: &mut Duel, ticks: u32, command: impl Fn(u32) -> UnitCommand) -> Vec<UnitState> {
    let states = (0..ticks).map(|tick| {
        duel.run(1, |_| command(tick));
        duel.state(duel.fighter).clone()
    });
    states.collect()
}

/// The sequences that the actions with a name play first.
fn poses(states: &[UnitState], action: &str) -> Vec<String> {
    let mut poses: Vec<String> = Vec::new();
    let mut before = "";
    for state in states {
        let name = state.body.sequence.name.as_deref().unwrap_or_default();
        if state.body.action == action && before != action {
            poses.push(name.to_owned());
        }
        before = state.body.action.as_str();
    }
    poses
}

fn jump(is_held: bool) -> UnitCommand {
    UnitCommand {
        jump: is_held,
        ..UnitCommand::default()
    }
}

#[test]
fn a_quick_step_to_each_way_plays_its_own_sequence() {
    let ways = [
        (Vec2::Y, "dash_forward"),
        (Vec2::NEG_Y, "dash_back"),
        (Vec2::NEG_X, "dash_side"),
        (Vec2::X, "dash_other_side"),
    ];
    for library in libraries() {
        for (stick, expected) in ways {
            let mut duel = duel(library, "pl0600");
            let states = states(&mut duel, STEP_TICKS, |_| push(stick));
            assert_eq!(poses(&states, "dash"), [expected]);
        }
    }
}

#[test]
fn a_shot_in_a_quick_step_has_a_pose_for_each_way() {
    let ways = [
        (Vec2::Y, "shot_8"),
        (Vec2::NEG_X, "shot_10"),
        (Vec2::NEG_Y, "shot_12"),
        (Vec2::X, "shot_14"),
    ];
    for library in libraries() {
        for (stick, expected) in ways {
            let mut duel = duel(library, "pl0600");
            duel.run(STEP_TICKS, |_| push(stick));
            duel.run(1, |_| UnitCommand {
                attack: true,
                ..push(stick)
            });
            let upper = duel
                .state(duel.fighter)
                .upper
                .as_ref()
                .expect("a shot of the upper body");
            assert_eq!(upper.sequence.name.as_deref(), Some(expected));
        }
    }
}

#[test]
fn a_fall_has_the_pose_that_goes_with_what_comes_before() {
    for library in libraries() {
        let mut jumper = duel(library, "pl0300");
        let jumps = states(&mut jumper, FLIGHT_TICKS, |tick| jump(tick < HELD_TICKS));
        assert_eq!(poses(&jumps, "fall"), ["fall"]);

        let mut jumper = duel(library, "pl0300");
        let jumps = states(&mut jumper, FLIGHT_TICKS, |tick| {
            jump(tick < HELD_TICKS || tick == LATE_TICK)
        });
        assert_eq!(
            poses(&jumps, "fall").last().map(String::as_str),
            Some("second_fall")
        );

        let mut flyer = duel(library, "pl0300");
        let boost = states(&mut flyer, FLIGHT_TICKS, |tick| UnitCommand {
            stick: if tick == CLIMB_TICKS { Vec2::Y } else { Vec2::ZERO },
            ..jump(tick < CLIMB_TICKS && tick % LATE_TICK < HELD_TICKS)
        });
        assert!(!poses(&boost, "boost_end").is_empty());
        assert_eq!(poses(&boost, "fall").last().map(String::as_str), Some("drop"));
    }
}

#[test]
fn the_script_of_a_boost_says_when_it_counts_as_one() {
    let boost = |library: &ContentLibrary, borg: &str| {
        let mut flyer = duel(library, borg);
        states(&mut flyer, FLIGHT_TICKS, |tick| UnitCommand {
            stick: if tick >= SECOND_TICK { Vec2::Y } else { Vec2::ZERO },
            ..jump(tick < HELD_TICKS)
        })
    };
    let counts = |states: &[UnitState], action: &str| {
        let states = states.iter().filter(|state| state.body.action == action);
        let counts = states.map(|state| state.body.stance == "boosting");
        counts.collect::<Vec<_>>()
    };
    for library in libraries() {
        let states = boost(library, "pl0300");
        assert!(counts(&states, "boost_start").iter().all(|counts| *counts));
        assert!(counts(&states, "boost").iter().all(|counts| *counts));
        assert!(counts(&states, "boost_end").iter().all(|counts| !counts));

        // This one only counts as in its boost until its clip ends.
        let states = boost(library, "pl0800");
        let counts = counts(&states, "boost");
        assert!(counts[0] && !counts[counts.len() - 1], "{counts:?}");
        // This one hangs in the air as it brakes, then falls.
        let states = boost(library, "pl0805");
        let end = states.iter().filter(|state| state.body.action == "boost_end");
        let (hangs, falls): (Vec<_>, Vec<_>) = end.partition(|state| state.body.sequence.mark != 0);
        assert!(
            hangs.len() > 2 && !falls.is_empty(),
            "{} {}",
            hangs.len(),
            falls.len()
        );
        for pair in hangs.windows(2) {
            // Only the stage changes its height.
            let is_pushed = pair[1].touches_ceiling || pair[1].touches_wall;
            assert_eq!(pair[1].vertical_speed, 0.0);
            assert!(is_pushed || pair[0].position.y == pair[1].position.y);
        }
        assert!(falls[falls.len() - 1].position.y < hangs[hangs.len() - 1].position.y);
    }
}

#[test]
fn a_boost_can_start_before_the_second_jump_rises() {
    const PUSH_TICK: u32 = LATE_TICK + 2;

    for library in libraries() {
        for (borg, wind_up) in [("pl0000", "air_jump_start"), ("pl0300", "jetpack_restart_windup")] {
            let mut flyer = duel(library, borg);
            let states = states(&mut flyer, LATE_TICK + HELD_TICKS, |tick| UnitCommand {
                stick: if tick >= PUSH_TICK { Vec2::Y } else { Vec2::ZERO },
                ..jump(!(HELD_TICKS..LATE_TICK).contains(&tick))
            });
            let [winds_up, starts, moves] = [0, 1, 2].map(|later| &states[PUSH_TICK as usize - 1 + later]);
            assert_eq!(winds_up.body.action, wind_up, "{borg}");
            assert_eq!(starts.body.action, "boost_start", "{borg}");
            // It gathers itself where it is before it moves.
            assert_eq!(starts.position, winds_up.position, "{borg}");
            assert_eq!(moves.speed, winds_up.speed / 2.0, "{borg}");
        }
    }
}

#[test]
fn a_push_during_a_boost_starts_another_one_at_its_end() {
    /// Ticks in which the stick is let go before it is pushed again, during the first boost.
    const PAUSE: Range<u32> = 45..50;

    for library in libraries() {
        // The boost of the first one goes on until it lands or has no gauge left.
        for (borg, pushed_boosts) in [("pl0615", 1), ("pl0704", 2)] {
            let boosts = |pushes_twice: bool| {
                let mut flyer = duel(library, borg);
                let states = states(&mut flyer, FLIGHT_TICKS, |tick| UnitCommand {
                    stick: if tick < SECOND_TICK || pushes_twice && PAUSE.contains(&tick) {
                        Vec2::ZERO
                    } else {
                        Vec2::Y
                    },
                    ..jump(tick < HELD_TICKS)
                });
                poses(&states, "boost").len()
            };
            assert_eq!([false, true].map(boosts), [1, pushed_boosts], "{borg}");
        }
    }
}

#[test]
fn a_knight_that_holds_the_jump_button_glides_down() {
    for library in libraries() {
        let mut knight = duel(library, "pl0205");
        let glide = states(&mut knight, FLIGHT_TICKS, |_| UnitCommand {
            stick: Vec2::Y * WALK_TILT,
            ..jump(true)
        });
        let is_spread = |state: &&UnitState| state.body.sequence.name.as_deref() == Some("glide_ahead");
        let gliding: Vec<_> = glide.iter().filter(is_spread).collect();
        assert!(gliding.len() > 2, "{}", gliding.len());
        let speeds: Vec<_> = gliding[1..].iter().map(|state| state.vertical_speed).collect();
        assert!(speeds.iter().all(|speed| *speed == speeds[0]), "{speeds:?}");

        let mut knight = duel(library, "pl0205");
        let fall = states(&mut knight, FLIGHT_TICKS, |tick| jump(tick < SECOND_TICK));
        assert_eq!(poses(&fall, "land").len(), 1);
        assert!(!fall.iter().any(|state| is_spread(&state)));
    }
}
