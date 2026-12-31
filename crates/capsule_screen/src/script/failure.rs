use std::error::Error;

use capsule_script::convert::number;
use glam::{Vec2, Vec3};
use rhai::{Array, Dynamic, EvalAltResult, Position};

/// What a function called by a script gives.
pub(super) type Outcome<T> = Result<T, Box<EvalAltResult>>;

/// Turns an error of the game into an error of the script that caused it.
pub(super) fn failure(error: impl Error + Send + Sync + 'static) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorSystem(String::new(), Box::new(error)))
}

/// Tells that a script gave a value of the wrong type.
pub(super) fn mismatch(expected: &str, actual: &str) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorMismatchDataType(
        expected.to_owned(),
        actual.to_owned(),
        Position::NONE,
    ))
}

/// The number a script gives to a function.
pub(super) fn decimal(value: &Dynamic) -> Outcome<f32> {
    number(value).map_err(|expected| mismatch(expected, value.type_name()))
}

/// The place or the direction a script gives to a function.
pub(super) fn vector(values: &Array) -> Outcome<Vec3> {
    let numbers: Vec<f32> = values.iter().filter_map(|value| number(value).ok()).collect();
    <[f32; 3]>::try_from(numbers)
        .map(Vec3::from_array)
        .map_err(|_| mismatch("a list of three numbers", "something else"))
}

/// Something across then upwards that a script gives to a function.
pub(super) fn pair(values: &Array) -> Outcome<Vec2> {
    let numbers: Vec<f32> = values.iter().filter_map(|value| number(value).ok()).collect();
    <[f32; 2]>::try_from(numbers)
        .map(Vec2::from_array)
        .map_err(|_| mismatch("a list of two numbers", "something else"))
}

/// The colour a script gives to a function, as red, green and blue.
pub(super) fn colour(channels: &[Dynamic; 3]) -> Outcome<Vec3> {
    let [red, green, blue] = channels;
    Ok(Vec3::new(decimal(red)?, decimal(green)?, decimal(blue)?))
}
