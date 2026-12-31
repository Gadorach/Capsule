use capsule_script::engine::DescribedFunctions as _;
use rhai::{Engine, INT};

/// Gives the scripts the letter a number stands for.
pub(super) fn register(engine: &mut Engine) {
    engine.describe_fn(
        "to_letter",
        ["number"],
        "The letter that has a number in Unicode.",
        to_letter,
    );
}

/// The letter that has a number in Unicode, or the sign of an unknown one.
fn to_letter(number: INT) -> char {
    let letter = u32::try_from(number).ok().and_then(char::from_u32);
    letter.unwrap_or(char::REPLACEMENT_CHARACTER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_is_no_letter_is_an_unknown_sign() {
        assert_eq!(to_letter(0x41), 'A');
        assert_eq!(
            [to_letter(-1), to_letter(0xd800)],
            [char::REPLACEMENT_CHARACTER; 2]
        );
    }
}
