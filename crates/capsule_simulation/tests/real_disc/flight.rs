//! Borgs that fly.

use capsule_content::definition::borg::MovementDefinition;
use capsule_simulation::angle::Heading;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec2;

use crate::duel::Duel;
use crate::side_step::push;
use crate::support::{WALK_TILT, libraries};

const PLANE: &str = "pl0d00";
/// The planes whose body folds: it only stands up straight in its robot form.
const FOLDED_PLANES: [&str; 2] = ["pl061b", "pl0620"];
/// The one among them that shoots with its upper body alone.
const SHOOTING_PLANE: &str = "pl0620";
/// The flying heads, which come back to level by themselves.
const LEVELLING_PLANES: [&str; 2] = ["pl0505", "pl0511"];
const FLOATING: &str = "pl0e02";
const REVERSING: &str = "pl0e01";
const HOVERING: [&str; 2] = ["pl0d02", "pl0d03"];
/// The one among them that slides while it shoots.
const SAUCER: &str = "pl0d02";
const WINGED: [&str; 2] = ["pl0a00", "pl0b00"];
/// Borgs with wings that shoot while they fly in any direction.
const ARCHERS: [&str; 14] = [
    "pl0a00", "pl0a01", "pl0a03", "pl0a05", "pl0a06", "pl0a0a", "pl0b00", "pl0b01", "pl0b02", "pl0b03",
    "pl0b04", "pl0b05", "pl0b06", "pl0b07",
];
/// The ones among them that also have a charged shot.
const CHARGED_ARCHERS: [&str; 6] = ["pl0a01", "pl0b00", "pl0b01", "pl0b02", "pl0b04", "pl0b06"];
const FAR: f32 = 2000.0;
/// Where the target of a step ahead that goes on straight is: a little behind it, and too far behind once it ends.
const JUST_BEHIND: f32 = -150.0;
/// Distance at which the largest borgs cannot push each other, and the reach of no strike.
const OUT_OF_TOUCH: f32 = 4000.0;
/// Time a plane takes to have its usual speed and to point where the stick wants.
const SETTLING_TICKS: u32 = 120;
const SHORT_TICKS: u32 = 30;
/// Longer than a step and what it takes to brake.
const STEP_TICKS: u32 = 60;
/// Tick of a step from which the player looks elsewhere.
const LOOK_ASIDE: u32 = 10;
/// Time any borg takes to gather a charged shot, after the one that starts with the button.
const GATHERING_TICKS: u32 = 600;
/// Time without a direction after which the next one is a tap.
const PAUSE_TICKS: u32 = 10;
/// Time a plane that climbs takes to dive below where it was, without reaching the ground.
const DIVE_TICKS: u32 = 60;

/// Speed of a plane that flies level: its engine pushes it no further.
fn usual_speed(movement: &MovementDefinition) -> f32 {
    movement.run.speed
}

fn held(way: Vec2, jump: bool) -> UnitCommand {
    UnitCommand {
        stick: way * WALK_TILT,
        jump,
        ..UnitCommand::default()
    }
}

fn after(duel: &mut Duel, ticks: u32, command: UnitCommand) -> UnitState {
    duel.run(ticks, |_| command);
    duel.state(duel.fighter).clone()
}

#[test]
fn a_plane_never_stops_and_the_stick_steers_it() {
    for library in libraries() {
        let id = PLANE.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let movement = &library.borgs[&id].movement;
        let start = after(&mut duel, SETTLING_TICKS, UnitCommand::default());
        assert_eq!(start.body.action, "fly");
        assert!(
            (start.speed - usual_speed(movement)).abs() < 0.1,
            "{}",
            start.speed
        );
        assert!(start.pitch.abs() < 0.1, "{}", start.pitch);

        let left = after(&mut duel, SHORT_TICKS, held(Vec2::NEG_X, false));
        let turn = left.facing.degrees() - start.facing.degrees();
        assert!(
            (turn + 360.0) % 360.0 < 180.0 && left.roll < 0.0,
            "{turn} {}",
            left.roll
        );

        let climbing = after(&mut duel, SHORT_TICKS, held(Vec2::NEG_Y, false));
        assert!(climbing.pitch > 10.0 && climbing.position.y > left.position.y);
        let diving = after(&mut duel, DIVE_TICKS, held(Vec2::Y, false));
        assert!(diving.pitch < -10.0 && diving.position.y < climbing.position.y);
    }
}

#[test]
fn a_plane_rushes_while_its_gauge_lasts_and_fills_it_again_in_the_air() {
    for library in libraries() {
        let id = PLANE.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let movement = &library.borgs[&id].movement;
        after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_Y, false));
        after(&mut duel, SETTLING_TICKS, UnitCommand::default());
        let rushing = after(&mut duel, SHORT_TICKS, held(Vec2::ZERO, true));
        assert_eq!(rushing.body.action, "fly_boost");
        assert!(rushing.speed > usual_speed(movement) && rushing.gauge < movement.gauge.maximum as f32);
        let back = after(&mut duel, SETTLING_TICKS, UnitCommand::default());
        assert_eq!(back.body.action, "fly");
        assert!((back.speed - usual_speed(movement)).abs() < 0.1, "{}", back.speed);
        assert!(back.gauge > rushing.gauge && !back.grounded);
    }
}

#[test]
fn a_plane_whose_body_folds_lies_flat_as_it_flies() {
    for library in libraries() {
        for id in FOLDED_PLANES {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            let aim = &library.borgs[&id].aim;
            for way in [Vec2::ZERO, Vec2::NEG_X] {
                after(&mut duel, SHORT_TICKS, held(way, false));
                let pose = &duel
                    .battle
                    .unit(duel.fighter)
                    .expect("the plane stays")
                    .pose()
                    .pose;
                let trunk = aim.waist.and_then(|slot| pose.in_slot(slot)).expect("a waist");
                assert!(trunk.y_axis.y.abs() < 0.5, "{id}: {}", trunk.y_axis);
            }
        }
    }
}

#[test]
fn a_plane_that_shoots_keeps_its_nose_up() {
    for library in libraries() {
        let id = SHOOTING_PLANE.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let climb = held(Vec2::NEG_Y, false);
        let mut pitch = after(&mut duel, SHORT_TICKS, climb).pitch;
        let mut has_shot = false;
        for tick in 0..SHORT_TICKS {
            let attack = tick == 0;
            let unit = after(&mut duel, 1, UnitCommand { attack, ..climb });
            assert!(unit.pitch > pitch, "{tick}: {} after {pitch}", unit.pitch);
            pitch = unit.pitch;
            has_shot |= unit
                .upper
                .is_some_and(|upper| upper.action == "planned_upper_shot");
        }
        assert!(has_shot);
    }
}

#[test]
fn a_flying_head_does_not_climb_as_steeply_as_a_plane() {
    for library in libraries() {
        let climb = |id: &str| {
            let mut duel = Duel::new(library, &id.parse().expect("a valid name"), FAR);
            after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_Y, false)).pitch
        };
        let steepest = climb(PLANE);
        for id in LEVELLING_PLANES {
            let pitch = climb(id);
            assert!(
                pitch > 5.0 && pitch < steepest / 2.0,
                "{id}: {pitch} and {steepest}"
            );
        }
    }
}

#[test]
fn a_borg_that_hovers_goes_up_with_the_jump_button_and_comes_down_alone() {
    for library in libraries() {
        for id in HOVERING {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            let movement = &library.borgs[&id].movement;
            let still = after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            assert_eq!(
                (still.body.action.as_str(), still.grounded),
                ("hover", true),
                "{id}"
            );

            let level = after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_X, false));
            assert_eq!(
                (level.body.action.as_str(), level.speed),
                ("hover_run", movement.run.speed),
                "{id}"
            );
            assert!(level.pitch < -15.0, "{id}: {}", level.pitch);
            let rising = after(&mut duel, SHORT_TICKS, held(Vec2::NEG_X, true));
            assert!(
                rising.floor_gap > level.floor_gap + 50.0,
                "{id}: {}",
                rising.floor_gap
            );
            assert!(rising.vertical_speed <= movement.limits.rise, "{id}");

            let falling = (0..SETTLING_TICKS)
                .map(|_| after(&mut duel, 1, UnitCommand::default()))
                .find(|state| state.body.action == "hover_fall")
                .expect("a unit that falls");
            let again = after(&mut duel, SHORT_TICKS, held(Vec2::ZERO, true));
            assert_eq!(again.body.action, "hover_rise_again", "{id}");
            assert!(again.floor_gap > falling.floor_gap, "{id}: {}", again.floor_gap);

            after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            let down = after(&mut duel, 5 * SETTLING_TICKS, UnitCommand::default());
            assert_eq!(
                (down.body.action.as_str(), down.grounded),
                ("hover", true),
                "{id}"
            );
            let rising = after(&mut duel, SHORT_TICKS, held(Vec2::ZERO, true));
            assert_eq!(rising.body.action, "hover_rise", "{id}");
        }
    }
}

/// What a unit is at each of the next ticks.
fn followed(duel: &mut Duel, ticks: u32, command: impl Fn(u32) -> UnitCommand) -> Vec<UnitState> {
    (0..ticks).map(|tick| after(duel, 1, command(tick))).collect()
}

fn during<'a>(states: &'a [UnitState], action: &str) -> Vec<&'a UnitState> {
    states
        .iter()
        .filter(|state| state.body.action == action)
        .collect()
}

#[test]
fn a_borg_that_hovers_starts_and_runs_a_tick_after_it_decides_to() {
    for library in libraries() {
        for id in HOVERING {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            let still = after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            let states = followed(&mut duel, SHORT_TICKS, |_| held(Vec2::NEG_X, false));
            let (start, run) = (during(&states, "hover_start"), during(&states, "hover_run"));
            assert_eq!(
                (start[0].position, start[0].facing),
                (still.position, still.facing),
                "{id}"
            );
            assert!(
                start[1].position != still.position && start[1].facing != still.facing,
                "{id}"
            );
            // The first tick of the run is the last one of the start, and ends its turn.
            assert_eq!(run[0].speed, start[1].speed, "{id}");
            assert_eq!(run[0].facing, run[0].heading, "{id}");
            assert_ne!(start[start.len() - 1].facing, run[0].facing, "{id}");
            assert_eq!(run[1].speed, library.borgs[&id].movement.run.speed, "{id}");
        }
    }
}

#[test]
fn a_borg_that_hovers_brakes_evenly_after_a_step_and_looks_for_its_target_again() {
    for library in libraries() {
        for id in HOVERING {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::untouched(library, &id, JUST_BEHIND);
            after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            // The player looks aside once the unit goes on straight.
            let states = followed(&mut duel, STEP_TICKS, |tick| UnitCommand {
                view: Heading::from_degrees(if tick < LOOK_ASIDE { 0.0 } else { 90.0 }),
                ..if tick < SHORT_TICKS / 2 {
                    push(Vec2::Y)
                } else {
                    UnitCommand::default()
                }
            });
            let braking = during(&states, "hover_dash_end");
            let speeds: Vec<_> = braking.iter().map(|state| state.speed).collect();
            let losses: Vec<_> = speeds.windows(2).skip(1).map(|pair| pair[0] - pair[1]).collect();
            assert!(losses.len() > 5, "{id}: {speeds:?}");
            assert!(
                losses.iter().all(|loss| (loss - speeds[0] / 10.0).abs() < 0.5),
                "{id}: {speeds:?}"
            );
            let turned = |state: &UnitState| state.heading.degrees().abs() > 1.0;
            assert!(!turned(braking[0]) && turned(braking[braking.len() - 1]), "{id}");
        }
    }
}

#[test]
fn a_saucer_goes_on_its_way_after_a_shot_that_slides() {
    for library in libraries() {
        let id = SAUCER.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let before = after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_X, false));
        let states = followed(&mut duel, SETTLING_TICKS, |tick| UnitCommand {
            attack: tick == 0,
            ..UnitCommand::default()
        });
        assert!(!during(&states, "sliding_gun_shot").is_empty());
        let next = states
            .iter()
            .skip_while(|state| state.body.action != "sliding_gun_shot")
            .find(|state| state.body.action != "sliding_gun_shot")
            .expect("a shot that ends");
        assert_eq!(next.heading, before.heading, "{}", next.body.action);
    }
}

#[test]
fn a_borg_that_floats_moves_level() {
    for library in libraries() {
        let id = FLOATING.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, OUT_OF_TOUCH);
        let still = duel.state(duel.fighter).clone();
        assert_eq!(still.body.action, "float");
        assert!(still.floor_gap > 100.0, "{}", still.floor_gap);
        let moving = after(&mut duel, 2 * SETTLING_TICKS, held(Vec2::NEG_X, true));
        assert_eq!(moving.body.action, "float_run");
        let way = moving.position - still.position;
        assert!(way.x > 0.0 && way.y == 0.0, "{way}");
        let end = after(&mut duel, 2 * SETTLING_TICKS, UnitCommand::default());
        assert_eq!((end.body.action.as_str(), end.speed), ("float", 0.0));
    }
}

#[test]
fn a_borg_that_goes_either_way_does_not_turn_to_what_is_behind_it() {
    for library in libraries() {
        let id = REVERSING.parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        let still = duel.state(duel.fighter).clone();
        let moving = after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_Y, false));
        assert_eq!(moving.body.action, "float_run_either_way");
        assert!((moving.facing.degrees() - still.facing.degrees()).abs() < 1.0);
        assert!(moving.position.z < still.position.z);
    }
}

/// Holds a command until the unit does an action.
fn until(duel: &mut Duel, action: &str, command: UnitCommand) -> UnitState {
    (0..5 * SETTLING_TICKS)
        .map(|_| after(duel, 1, command))
        .find(|state| state.body.action == action)
        .unwrap_or_else(|| panic!("no {action} after {}", duel.state(duel.fighter).body.action))
}

#[test]
fn a_borg_with_wings_stays_in_the_air_while_the_player_wants_it() {
    for library in libraries() {
        for id in WINGED {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            let speed = library.borgs[&id].movement.run.speed;
            until(&mut duel, "soar", held(Vec2::ZERO, true));
            let still = after(&mut duel, SETTLING_TICKS, held(Vec2::ZERO, true));
            let later = after(&mut duel, SETTLING_TICKS, held(Vec2::ZERO, true));
            assert_eq!(later.body.action, "soar", "{id}");
            assert!(
                later.floor_gap > 0.0 && (later.position.y - still.position.y).abs() < 0.1,
                "{id}"
            );

            let flying = until(&mut duel, "soar_run", held(Vec2::NEG_X, false));
            let far = after(&mut duel, SETTLING_TICKS, held(Vec2::NEG_X, false));
            assert_eq!((far.body.action.as_str(), far.speed), ("soar_run", speed), "{id}");
            assert_eq!(far.position.y, flying.position.y, "{id}");

            after(&mut duel, PAUSE_TICKS, UnitCommand::default());
            let heights: Vec<_> = (0..SHORT_TICKS)
                .map(|_| after(&mut duel, 1, push(Vec2::NEG_X)))
                .filter(|state| state.body.action.starts_with("soar_dash"))
                .map(|state| state.position.y)
                .collect();
            assert!(heights.len() > 1, "{id}");
            assert!(
                heights.iter().all(|height| *height == heights[0]),
                "{id}: {heights:?}"
            );

            until(&mut duel, "fall", UnitCommand::default());
            until(&mut duel, "idle", UnitCommand::default());
        }
    }
}

#[test]
fn a_borg_with_wings_rushes_until_its_gauge_is_empty_or_the_button_is_pressed_again() {
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for id in WINGED {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            let boost = library.borgs[&id].movement.boost;
            after(&mut duel, 1, special);
            let rushing = until(&mut duel, "swoop", UnitCommand::default());
            assert!(rushing.speed >= boost.speed, "{id}: {}", rushing.speed);
            let empty = until(&mut duel, "swoop_end", UnitCommand::default());
            assert!(empty.gauge <= 0.0, "{id}: {}", empty.gauge);
            until(&mut duel, "idle", UnitCommand::default());

            after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            after(&mut duel, 1, special);
            until(&mut duel, "swoop", UnitCommand::default());
            after(&mut duel, SHORT_TICKS, UnitCommand::default());
            let stopped = after(&mut duel, 1, special);
            assert_eq!(stopped.body.action, "swoop_end", "{id}");
            assert!(stopped.gauge > 0.0, "{id}: {}", stopped.gauge);
        }
    }
}

#[test]
fn the_gauge_of_a_borg_with_wings_stays_as_it_is_from_the_start_of_its_rush() {
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for id in WINGED {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            after(&mut duel, 1, special);
            until(&mut duel, "swoop", UnitCommand::default());
            until(&mut duel, "swoop_end", UnitCommand::default());
            let filling = (0..SETTLING_TICKS)
                .map(|_| after(&mut duel, 1, UnitCommand::default()))
                .find(|state| state.gauge > 0.0)
                .unwrap_or_else(|| panic!("the gauge of {id} stays empty"));
            let first = after(&mut duel, 1, special);
            assert_eq!(first.body.role, "swoop_start", "{id}");
            let last = after(&mut duel, 1, UnitCommand::default());
            assert_eq!(last.body.role, "swoop_start", "{id}");
            assert!(
                filling.gauge <= first.gauge && first.gauge == last.gauge,
                "{id}: {}, {}, {}",
                filling.gauge,
                first.gauge,
                last.gauge
            );
        }
    }
}

#[test]
fn a_shot_of_a_borg_with_wings_takes_the_place_of_its_rush_and_ends() {
    let attack = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for id in ARCHERS {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, OUT_OF_TOUCH);
            after(&mut duel, 1, special);
            until(&mut duel, "swoop", UnitCommand::default());
            let ready = after(&mut duel, SHORT_TICKS, UnitCommand::default());
            assert_eq!(ready.body.action, "swoop", "{id}");
            let shooting = after(&mut duel, 1, attack);
            assert_eq!(shooting.body.action, "strafe_shot", "{id}");
            let later = after(&mut duel, SHORT_TICKS, UnitCommand::default());
            assert!(
                later.body.action == "strafe_shot" && later.gauge == shooting.gauge,
                "{id}: {} {}",
                later.body.action,
                later.gauge
            );
            let over = (0..SETTLING_TICKS)
                .map(|_| after(&mut duel, 1, UnitCommand::default()))
                .find(|state| state.body.action != "strafe_shot")
                .unwrap_or_else(|| panic!("the shot of {id} never ends"));
            assert!(
                over.body.action == "soar" || over.body.action == "idle",
                "{id}: {}",
                over.body.action
            );
            assert!(
                over.ammunition["shot"].count < ready.ammunition["shot"].count,
                "{id}"
            );
        }
    }
}

#[test]
fn a_charged_shot_that_comes_from_a_rush_does_not_let_the_gauge_fill() {
    let gathering = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    let climbing = UnitCommand {
        jump: true,
        ..gathering
    };
    let special = UnitCommand {
        special: true,
        ..gathering
    };
    for library in libraries() {
        for id in CHARGED_ARCHERS {
            let id = id.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, OUT_OF_TOUCH);
            after(&mut duel, GATHERING_TICKS, gathering);
            after(&mut duel, SHORT_TICKS, climbing);
            after(&mut duel, 1, special);
            until(&mut duel, "swoop", gathering);
            let ready = after(&mut duel, SHORT_TICKS, gathering);
            assert_eq!(ready.body.action, "swoop", "{id}");
            let first = after(&mut duel, 1, UnitCommand::default());
            assert_eq!(first.body.role, "shot_charged_in_air", "{id}");
            let shot = std::iter::repeat_with(|| after(&mut duel, 1, UnitCommand::default()));
            let shot = shot
                .take(SETTLING_TICKS as usize)
                .take_while(|state| state.body.role == first.body.role);
            let gauges: Vec<_> = shot.map(|state| state.gauge).collect();
            let gauge = library.borgs[&id].movement.gauge;
            let delay = usize::try_from(gauge.refill_delay).expect("a time");
            assert!(gauges.len() > delay, "{id}: {}", gauges.len());
            assert!(gauges.iter().all(|left| *left == first.gauge), "{id}: {gauges:?}");
            let last = after(&mut duel, SETTLING_TICKS, UnitCommand::default());
            assert!(last.gauge > first.gauge, "{id}: {}", last.gauge);
        }
    }
}
