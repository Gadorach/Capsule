use glam::{Quat, Vec3, Vec3Swizzles};
use rhai::{Array, Dynamic, Engine, EvalAltResult, FLOAT, INT, Position};

use super::given_number::{Checked, given_number};
use crate::angle::{Heading, turned_to};

const VECTOR: &str = "Vector";
const NUMBERS: &str = "three numbers";
/// What a script that does not give a place should have given.
const EXPECTED: &str = "a vector";

/// Gives the scripts places and directions in the arena.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Vec3>(VECTOR)
        .register_get("x", |vector: &mut Vec3| vector.x)
        .register_get("y", |vector: &mut Vec3| vector.y)
        .register_get("z", |vector: &mut Vec3| vector.z)
        .register_get("length", |vector: &mut Vec3| vector.length())
        .register_get("heading", |vector: &mut Vec3| Heading::of(vector.xz()).degrees())
        .register_get("pitch", |vector: &mut Vec3| {
            libm::atan2f(vector.y, vector.xz().length()).to_degrees()
        })
        .register_get("normalized", |vector: &mut Vec3| vector.normalize_or_zero())
        .register_get("level", |vector: &mut Vec3| vector.with_y(0.0))
        .register_fn("vector", vector)
        .register_fn("vector", vector_of)
        .register_fn("turned", turned)
        .register_fn("+", |first: Vec3, second: Vec3| first + second)
        .register_fn("-", |first: Vec3, second: Vec3| first - second)
        .register_fn("-", |vector: Vec3| -vector)
        .register_fn("*", |vector: Vec3, share: FLOAT| vector * share)
        .register_fn("*", |vector: Vec3, share: INT| vector * share as FLOAT)
        .register_fn("*", |first: Vec3, second: Vec3| first * second)
        .register_fn("dot", |first: Vec3, second: Vec3| first.dot(second))
        .register_fn("cross", |first: Vec3, second: Vec3| first.cross(second))
        .register_fn(
            "towards",
            |from: Vec3, to: Vec3, share: Dynamic| -> Checked<Vec3> {
                Ok(from.lerp(to, given_number(&share)?))
            },
        )
        .register_fn(
            "turned_to",
            |from: Vec3, to: Vec3, limit: Dynamic| -> Checked<Vec3> {
                Ok(turned_to(from, to, given_number(&limit)?))
            },
        )
        .register_fn(
            "raised_to",
            |from: Vec3, to: Vec3, limit: Dynamic| -> Checked<Vec3> {
                Ok(raised_to(from, to, given_number(&limit)?))
            },
        )
        .register_fn(
            "turned_around",
            |vector: Vec3, axis: Vec3, angle: Dynamic| -> Checked<Vec3> {
                let angle = given_number(&angle)?.to_radians();
                let axis = axis.try_normalize();
                Ok(axis.map_or(vector, |axis| Quat::from_axis_angle(axis, angle) * vector))
            },
        )
        .register_fn("forward", |heading: Dynamic| -> Checked<Vec3> {
            Ok(Heading::from_degrees(given_number(&heading)?).vector())
        })
        .register_fn("forward", |heading: Dynamic, pitch: Dynamic| -> Checked<Vec3> {
            let pitch = given_number(&pitch)?.to_radians();
            let ahead = Heading::from_degrees(given_number(&heading)?).vector();
            Ok(ahead * libm::cosf(pitch) + Vec3::Y * libm::sinf(pitch))
        });
}

/// A direction whose heading and whose height go to those of another one, each of them by `limit` degrees at most.
fn raised_to(from: Vec3, to: Vec3, limit: FLOAT) -> Vec3 {
    let height = |way: Vec3| libm::atan2f(way.y, way.xz().length()).to_degrees();
    let heading = Heading::of(from.xz());
    let turn = heading.turn_to(Heading::of(to.xz())).clamp(-limit, limit);
    let raise = (height(to) - height(from)).clamp(-limit, limit);
    let raised = (height(from) + raise).to_radians();
    heading.turned(turn).vector() * libm::cosf(raised) + Vec3::Y * libm::sinf(raised)
}

/// A direction given along the axes of something that is turned, in degrees.
fn turned(way: Vec3, pitch: Dynamic, yaw: Dynamic, roll: Dynamic) -> Checked<Vec3> {
    let axes = Quat::from_rotation_y(given_number(&yaw)?.to_radians())
        * Quat::from_rotation_z(given_number(&roll)?.to_radians())
        * Quat::from_rotation_x(given_number(&pitch)?.to_radians());
    Ok(axes * way)
}

/// A place or a direction from the list of its three numbers.
fn vector_of(numbers: Array) -> Checked<Vec3> {
    let missing = |numbers: Array| {
        let count = numbers.len().to_string();
        EvalAltResult::ErrorMismatchDataType(NUMBERS.to_owned(), count, Position::NONE)
    };
    let [x, y, z] = <[Dynamic; 3]>::try_from(numbers).map_err(missing)?;
    vector(x, y, z)
}

/// The place or the direction that a script gives.
pub(crate) fn given_vector(value: Dynamic) -> Result<Vec3, &'static str> {
    value
        .try_cast()
        .filter(|vector: &Vec3| vector.is_finite())
        .ok_or(EXPECTED)
}

/// A place or a direction from its three numbers.
fn vector(x: Dynamic, y: Dynamic, z: Dynamic) -> Checked<Vec3> {
    Ok(Vec3::new(given_number(&x)?, given_number(&y)?, given_number(&z)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate<T: Clone + Send + Sync + 'static>(text: &str) -> T {
        let mut engine = Engine::new();
        register(&mut engine);
        engine.eval(text).expect("a valid text")
    }

    #[test]
    fn vectors_are_added_and_multiplied() {
        let sum: Vec3 = evaluate("vector(1, 2.0, 3) * 2 - vector(0, 1, 0)");
        assert_eq!(sum, Vec3::new(2.0, 3.0, 6.0));
        let length: f32 = evaluate("vector(3, 9, 4).level.length");
        assert_eq!(length, 5.0);
    }

    #[test]
    fn a_vector_is_made_of_its_heading_and_its_pitch() {
        let way: Vec3 = evaluate("forward(90.0, 30.0)");
        assert!(way.abs_diff_eq(Vec3::new(0.866_025, 0.5, 0.0), 0.001), "{way}");
        let pitch: f32 = evaluate("forward(-140.0, -20.0).pitch");
        assert!((pitch + 20.0).abs() < 0.001, "{pitch}");
    }

    #[test]
    fn a_list_of_three_numbers_is_a_vector() {
        let vector: Vec3 = evaluate("vector([1, 2.5, -3])");
        assert_eq!(vector, Vec3::new(1.0, 2.5, -3.0));
        let mut engine = Engine::new();
        register(&mut engine);
        assert!(engine.eval::<Vec3>("vector([1, 2])").is_err());
    }

    #[test]
    fn a_direction_follows_what_is_turned() {
        let ahead: Vec3 = evaluate("turned(vector(0, 0, 1), -45.0, 90.0, 0.0)");
        assert!(ahead.abs_diff_eq(Vec3::new(0.707, 0.707, 0.0), 0.001), "{ahead}");
        let height: Vec3 = evaluate("turned(vector(0, 1, 0), 0.0, 0.0, 90.0)");
        assert!(height.abs_diff_eq(Vec3::NEG_X, 0.001), "{height}");
    }

    #[test]
    fn a_direction_turns_and_rises_apart() {
        let near: Vec3 = evaluate("raised_to(vector(0, 0, 1), vector(1, 0, 0), 30.0)");
        assert!(near.abs_diff_eq(Vec3::new(0.5, 0.0, 0.866), 0.001), "{near}");
        let above: Vec3 = evaluate("raised_to(vector(0, 0, 1), vector(0, 1, 1), 90.0)");
        assert!(above.abs_diff_eq(Vec3::new(0.0, 0.707, 0.707), 0.001), "{above}");
    }

    #[test]
    fn a_vector_turns_around_another_one() {
        for angle in ["90.0", "90"] {
            let turned: Vec3 = evaluate(&format!(
                "turned_around(vector(0, 0, 1), vector(0, 4, 0), {angle})"
            ));
            assert!(turned.abs_diff_eq(Vec3::X, 0.001), "{turned}");
        }
    }
}
