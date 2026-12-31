use rhai::{Dynamic, INT, ImmutableString};

const NUMBER: &str = "a number";
const WHOLE_NUMBER: &str = "a whole number";
const TRUTH: &str = "true or false";
const TEXT: &str = "a text";
const TEXTS: &str = "a text, a list of them or nothing";

/// The number a script gives.
///
/// # Errors
/// Gives what is expected when the value is something else.
pub fn number(value: &Dynamic) -> Result<f32, &'static str> {
    let whole = value.as_int().map(|whole| whole as f32);
    value.as_float().or(whole).map_err(|_| NUMBER)
}

/// The whole number a script gives.
///
/// # Errors
/// Gives what is expected when the value is something else.
pub fn whole_number(value: &Dynamic) -> Result<INT, &'static str> {
    value.as_int().map_err(|_| WHOLE_NUMBER)
}

/// The truth a script gives.
///
/// # Errors
/// Gives what is expected when the value is something else.
pub fn truth(value: &Dynamic) -> Result<bool, &'static str> {
    value.as_bool().map_err(|_| TRUTH)
}

/// The text a script gives.
///
/// # Errors
/// Gives what is expected when the value is something else.
pub fn text(value: Dynamic) -> Result<ImmutableString, &'static str> {
    value.into_immutable_string().map_err(|_| TEXT)
}

/// The texts a script gives: one, a list of them, or nothing.
///
/// # Errors
/// Gives what is expected when the value is something else.
pub fn texts(value: Dynamic) -> Result<Vec<ImmutableString>, &'static str> {
    if value.is_unit() {
        return Ok(Vec::new());
    }
    let values = if value.is_array() {
        value.into_array().map_err(|_| TEXTS)?
    } else {
        vec![value]
    };
    let texts = values.into_iter().map(Dynamic::into_immutable_string);
    texts.collect::<Result<_, _>>().map_err(|_| TEXTS)
}
