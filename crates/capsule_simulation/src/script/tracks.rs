use capsule_content::definition::common::numbers_at;
use capsule_script::convert::number;
use glam::Vec3;
use rhai::{Array, Dynamic, Engine, EvalAltResult, FLOAT, INT, Position};

const EXPECTED: &str = "a list of moments, each one with its number or its three numbers";

/// Gives the scripts the values that change from one moment to the next.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_fn("track", |keys: Array, moment: FLOAT| track(&keys, moment))
        .register_fn("track", |keys: Array, moment: INT| track(&keys, moment as FLOAT));
}

/// Value at a moment between those of a list, the first and the last ones going on before and after it.
pub(crate) fn track(keys: &[Dynamic], moment: FLOAT) -> Result<Dynamic, Box<EvalAltResult>> {
    // Shot sizes and opacity tracks are sampled every frame. Decode short
    // tracks on the stack, retaining the first key's result type.
    let mut moments = smallvec::SmallVec::<[[FLOAT; 4]; 8]>::new();
    let mut is_vector = false;
    for value in keys {
        let k = key(value).ok_or_else(unreadable)?;
        if moments.is_empty() {
            is_vector = k.is_vector;
        }
        moments.push(k.numbers);
    }
    let [_, x, y, z] = numbers_at(&moments, moment).ok_or_else(unreadable)?;
    Ok(if is_vector {
        Dynamic::from(Vec3::new(x, y, z))
    } else {
        x.into()
    })
}

/// A value at a moment, which comes first, a lone number being the first one of the three.
struct Key {
    numbers: [FLOAT; 4],
    is_vector: bool,
}

fn key(key: &Dynamic) -> Option<Key> {
    let numbers = key.read_lock::<Array>()?;
    match numbers.as_slice() {
        [moment, value] => Some(Key {
            numbers: [number(moment).ok()?, number(value).ok()?, 0.0, 0.0],
            is_vector: false,
        }),
        [moment, x, y, z] => Some(Key {
            numbers: [
                number(moment).ok()?,
                number(x).ok()?,
                number(y).ok()?,
                number(z).ok()?,
            ],
            is_vector: true,
        }),
        _ => None,
    }
}

fn unreadable() -> Box<EvalAltResult> {
    EvalAltResult::ErrorMismatchDataType(EXPECTED.to_owned(), "something else".to_owned(), Position::NONE)
        .into()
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
    fn a_number_goes_from_one_moment_to_the_next() {
        let at = |moment: &str| -> f32 { evaluate(&format!("track([[0, 1], [2, 3.0], [12, 0]], {moment})")) };
        assert_eq!([at("0"), at("1"), at("7"), at("20")], [1.0, 2.0, 1.5, 0.0]);
    }

    #[test]
    fn three_numbers_make_a_vector() {
        let sizes: Vec3 = evaluate("track([[0, 1, 1, 1], [10, 2.0, 1, 3]], 5.0)");
        assert_eq!(sizes, Vec3::new(1.5, 1.0, 2.0));
    }

    #[test]
    fn a_list_without_moments_is_not_read() {
        let mut engine = Engine::new();
        register(&mut engine);
        assert!(engine.eval::<Dynamic>("track([], 1)").is_err());
        assert!(engine.eval::<Dynamic>("track([[1]], 1)").is_err());
    }
}
