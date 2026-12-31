use capsule_script::convert::number;
use rhai::{Dynamic, EvalAltResult, FLOAT, Position};

/// What a function gives when a script may have given it something else than what it expects.
pub(super) type Checked<T> = Result<T, Box<EvalAltResult>>;

/// The number that a script gives, whether it is written with decimals or not.
pub(super) fn given_number(value: &Dynamic) -> Checked<FLOAT> {
    number(value).map_err(|expected| {
        let actual = value.type_name().to_owned();
        EvalAltResult::ErrorMismatchDataType(expected.to_owned(), actual, Position::NONE).into()
    })
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::*;

    #[test]
    fn a_whole_number_is_a_number_too() {
        let given = |value: Dynamic| given_number(&value).ok();
        assert_eq!(given(Dynamic::from_int(3 as INT)), Some(3.0));
        assert_eq!(given(Dynamic::from_float(0.5)), Some(0.5));
        assert_eq!(given("three".into()), None);
    }
}
