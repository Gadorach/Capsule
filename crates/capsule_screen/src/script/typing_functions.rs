use capsule_script::engine::DescribedFunctions as _;
use rhai::{Engine, INT};

use super::ScreenState;
use crate::board::Shared;
use crate::input::TypedText;

/// Gives the scripts what the player writes with a keyboard.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_get(
            "writes",
            "Whether the letters of the keyboard are written instead of being the buttons that some of them stand for.",
            |screen: &mut Shared<ScreenState>| screen.lock().typed.is_open,
        )
        .describe_set(
            "writes",
            "Whether the letters of the keyboard are written instead of being the buttons that some of them stand for.",
            |screen: &mut Shared<ScreenState>, writes: bool| {
                screen.lock().typed.is_open = writes;
            },
        )
        .describe_get(
            "typed",
            "What the player has written with the keyboard since the last tick, which has a line break for the key that ends it.",
            |screen: &mut Shared<ScreenState>| screen.lock().typed.text().to_owned(),
        )
        .describe_fn(
            "written",
            ["screen", "text", "most"],
            "A text once what the player has written since the last tick is added to it or has erased its end, with `most` letters at most.",
            |screen: &mut Shared<ScreenState>, text: &str, most: INT| {
                written(text, screen.lock().typed.text(), usize::try_from(most).unwrap_or_default())
            },
        );
}

fn written(text: &str, typed: &str, most: usize) -> String {
    let mut letters: Vec<_> = text.chars().collect();
    for letter in typed.chars() {
        if letter == TypedText::ERASE {
            letters.pop();
        } else if letter != TypedText::END && letters.len() < most {
            letters.push(letter);
        }
    }
    letters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_grows_and_shrinks_with_what_is_typed() {
        assert_eq!(written("Ko", "u", 16), "Kou");
        assert_eq!(written("É", "\u{8}\u{8}ab", 16), "ab");
        assert_eq!(written("abc", "de\u{8}f", 4), "abcf");
        assert_eq!(written("ab", "c\n", 16), "abc");
    }
}
