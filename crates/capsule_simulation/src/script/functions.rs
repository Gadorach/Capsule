use capsule_script::engine::register_for_either_number;
use rhai::{Array, Dynamic, Engine, FLOAT, INT};

use super::given_number::{Checked, given_number};
use crate::angle::{Heading, turn_length, turn_step};

const HALF_TURN: FLOAT = 180.0;
/// Multiplier that changes nothing.
const NEUTRAL: FLOAT = 1.0;

/// Gives the scripts the functions of the game.
pub(crate) fn register(engine: &mut Engine) {
    register_for_either_number(engine, "angle_between", |from, to| {
        Heading::from_degrees(from).turn_to(Heading::from_degrees(to))
    });
    register_for_either_number(engine, "climb_angle", climb_angle);
    engine
        .register_fn("direction", direction)
        .register_fn("direction", |angle: INT, count: INT| {
            direction(angle as FLOAT, count)
        })
        .register_fn(
            "approach",
            |from: Dynamic, to: Dynamic, step: Dynamic| -> Checked<FLOAT> {
                let [from, to] = [heading(&from)?, heading(&to)?];
                Ok(from.approached(to, given_number(&step)?).degrees())
            },
        )
        .register_fn(
            "turn",
            |from: Dynamic, to: Dynamic, share: Dynamic| -> Checked<FLOAT> {
                let [from, to] = [heading(&from)?, heading(&to)?];
                Ok(from.turned(from.turn_to(to) * given_number(&share)?).degrees())
            },
        )
        .register_fn("turn_step", |turn: FLOAT, ticks: INT| {
            turn_step(turn, u32::try_from(ticks).unwrap_or_default())
        })
        .register_fn("turn_length", |turn: FLOAT, ticks: INT| {
            INT::from(turn_length(turn, u32::try_from(ticks).unwrap_or_default()))
        })
        .register_fn("steps_lost", steps_lost)
        .register_fn("at", at)
        .register_fn("at", |curves: Array, number: INT, step: INT| {
            at(curve(curves, number), step)
        });
}

/// The heading that a script gives, in degrees.
fn heading(value: &Dynamic) -> Checked<Heading> {
    given_number(value).map(Heading::from_degrees)
}

/// Angle above the horizon of what goes up at a speed and ahead at another one, in degrees.
fn climb_angle(rise: FLOAT, run: FLOAT) -> FLOAT {
    libm::atan2f(rise, run).to_degrees()
}

/// Position of what is left in a curve of `steps` steps that goes from everything left to nothing left.
pub(super) fn steps_lost(left: FLOAT, full: FLOAT, steps: INT) -> INT {
    let left = if full > 0.0 {
        (left * steps as FLOAT / full) as INT
    } else {
        0
    };
    (steps - left).clamp(0, (steps - 1).max(0))
}

/// One of several curves, which is empty when there is none with that number.
fn curve(curves: Array, number: INT) -> Array {
    let curve = usize::try_from(number)
        .ok()
        .and_then(|number| curves.into_iter().nth(number));
    curve.and_then(Dynamic::try_cast).unwrap_or_default()
}

/// Value of a curve of multipliers at a step, the last one after its end, and 1 for an empty curve.
fn at(curve: Array, step: INT) -> FLOAT {
    let last = curve.len().saturating_sub(1);
    let step = usize::try_from(step).unwrap_or_default().min(last);
    curve
        .get(step)
        .and_then(|value| value.as_float().ok())
        .unwrap_or(NEUTRAL)
}

/// Position of an angle among `count` directions, from straight ahead to the opposite way.
fn direction(angle: FLOAT, count: INT) -> INT {
    let last = (count - 1).max(0);
    let position = libm::roundf(angle.abs() / HALF_TURN * last as FLOAT) as INT;
    position.clamp(0, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_climb_as_fast_as_the_way_ahead_is_half_a_right_angle() {
        assert_eq!(climb_angle(20.0, 20.0), 45.0);
        assert_eq!(climb_angle(-20.0, 20.0), -45.0);
        assert_eq!(climb_angle(0.0, 20.0), 0.0);
    }

    #[test]
    fn a_turn_is_sorted_among_directions() {
        let positions: Vec<_> = [0.0, 20.0, -45.0, 100.0, 180.0]
            .map(|angle| direction(angle, 5))
            .to_vec();
        assert_eq!(positions, [0, 0, 1, 2, 4]);
        assert_eq!(direction(90.0, 3), 1);
        assert_eq!(direction(90.0, 0), 0);
    }

    #[test]
    fn what_is_lost_gives_the_step() {
        let steps = [
            (100.0, 100.0),
            (50.0, 100.0),
            (3.0, 100.0),
            (0.0, 100.0),
            (0.0, 0.0),
        ];
        assert_eq!(
            steps.map(|(left, full)| steps_lost(left, full, 32)),
            [0, 16, 31, 31, 31]
        );
    }

    #[test]
    fn a_curve_goes_on_with_its_last_value() {
        let steps: Array = vec![1.5_f32.into(), 0.5_f32.into()];
        assert_eq!([0, 1, 7].map(|step| at(steps.clone(), step)), [1.5, 0.5, 0.5]);
        assert_eq!(at(Array::new(), 3), 1.0);
        assert_eq!(at(curve(vec![steps.into()], 0), 0), 1.5);
        assert_eq!(at(curve(Array::new(), 4), 0), 1.0);
    }
}
