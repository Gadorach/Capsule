use std::collections::BTreeMap;

use capsule_model::text::{TextFile, TextToken};
use capsule_script::convert::{number, truth, whole_number};
use capsule_script::engine::DescribedFunctions as _;
use rhai::{Dynamic, Engine, INT, ImmutableString};

use super::fitting_field::{filling, filling_name, hold, own, told};
use super::handle_field::{HandleField, register_fields};
use crate::board::{Actor, Shared, Text, TextStance};

const COUNT: &str = "a positive number";
const STANCE: &str = "flat, upright or lying";

const FIELDS: &[HandleField<Text>] = &[
    HandleField {
        name: "visible",
        comment: "Whether the text is drawn.",
        read: |text| text.is_visible.into(),
        write: Some(|text, value| truth(value).map(|value| text.is_visible = value)),
    },
    HandleField {
        name: "x",
        comment: "Place of the first letter across.",
        read: |text| text.place.x.into(),
        write: Some(|text, value| number(value).map(|value| text.place.x = value)),
    },
    HandleField {
        name: "y",
        comment: "Place of the first letter upwards.",
        read: |text| text.place.y.into(),
        write: Some(|text, value| number(value).map(|value| text.place.y = value)),
    },
    HandleField {
        name: "z",
        comment: "Depth of the first letter.",
        read: |text| text.place.z.into(),
        write: Some(|text, value| number(value).map(|value| text.place.z = value)),
    },
    HandleField {
        name: "size",
        comment: "What the size of the letters is multiplied by.",
        read: |text| text.size.into(),
        write: Some(|text, value| number(value).map(|value| text.size = value)),
    },
    HandleField {
        name: "advance",
        comment: "Distance between two letters of the usual width.",
        read: |text| text.advance.into(),
        write: Some(|text, value| number(value).map(|value| text.advance = value)),
    },
    HandleField {
        name: "colour",
        comment: "Position of its colour in the palette of the screen.",
        read: |text| count(text.colour),
        write: Some(|text, value| position(value).map(|value| text.colour = value)),
    },
    HandleField {
        name: "opacity",
        comment: "Its opacity, from 0 to 1.",
        read: |text| text.opacity.into(),
        write: Some(|text, value| number(value).map(|value| text.opacity = value)),
    },
    HandleField {
        name: "fit",
        comment: "How it takes the room of a wider picture, or nothing to do as its layer: `whole`, `reaching`, `across`, `upwards`, `stretched` or `covering`.",
        read: |text| match text.fitting.filling {
            Some(filling) => filling_name(filling).into(),
            None => Dynamic::UNIT,
        },
        write: Some(|text, value| own(value, filling).map(|value| text.fitting.filling = value)),
    },
    HandleField {
        name: "hold",
        comment: "How much it goes with the sides of a wider picture, across then upwards, or nothing to do as its layer.",
        read: |text| text.fitting.hold.map_or(Dynamic::UNIT, told),
        write: Some(|text, value| own(value, hold).map(|value| text.fitting.hold = value)),
    },
    HandleField {
        name: "shown",
        comment: "How many letters are shown, the spaces not counting.",
        read: |text| count(text.shown.unwrap_or_else(|| text.length())),
        write: Some(|text, value| position(value).map(|value| text.shown = Some(value))),
    },
    HandleField {
        name: "length",
        comment: "How many letters it has, the spaces not counting.",
        read: |text| count(text.length()),
        write: None,
    },
    HandleField {
        name: "lines",
        comment: "How many lines it has.",
        read: |text| count(text.line_count()),
        write: None,
    },
    HandleField {
        name: "columns",
        comment: "How many letters and spaces its longest line has.",
        read: |text| count(text.column_count()),
        write: None,
    },
    HandleField {
        name: "width",
        comment: "Width of its longest line, in letters of the usual width.",
        read: |text| text.width().into(),
        write: None,
    },
    HandleField {
        name: "stance",
        comment: "How it stands in its layer: `flat`, `upright` or `lying`.",
        read: |text| {
            let named = TextStance::NAMES
                .into_iter()
                .find(|(_, stance)| *stance == text.stance);
            named.map_or(Dynamic::UNIT, |(name, _)| name.into())
        },
        write: Some(|text, value| {
            let name = value.read_lock::<ImmutableString>().ok_or(STANCE)?;
            text.stance = name.parse().map_err(|_| STANCE)?;
            Ok(())
        }),
    },
    HandleField {
        name: "is_complete",
        comment: "Whether every letter is shown.",
        read: |text| text.is_complete().into(),
        write: None,
    },
];

/// Gives the scripts what they need to move and change a text.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Shared<Text>>("Text")
        .describe_fn(
            "show_all",
            ["text"],
            "Shows every letter.",
            |text: &mut Shared<Text>| text.lock().shown = None,
        )
        .describe_fn(
            "write",
            ["text", "written"],
            "Replaces what is written, `{colour 21}` giving its colour to what follows.",
            |text: &mut Shared<Text>, written: &str| {
                let mut text = text.lock();
                text.tokens = text.file.write(written);
            },
        )
        .describe_fn(
            "follow",
            ["text", "actor"],
            "Counts the places of the text from where a piece is now, with its turn and its size.",
            |text: &mut Shared<Text>, actor: Shared<Actor>| {
                let frame = actor.lock().pose().joints.first().copied();
                text.lock().frame = frame.unwrap_or_default();
            },
        );
    register_fields(engine, FIELDS, |text: &Shared<Text>| text);
}

/// Replaces the variables of a text of a file by what they stand for.
pub(super) fn filled(
    file: &TextFile,
    tokens: &[TextToken],
    variables: &BTreeMap<usize, String>,
) -> Vec<TextToken> {
    let mut written = Vec::with_capacity(tokens.len());
    for &token in tokens {
        match token {
            TextToken::Variable(number) => {
                let text = variables.get(&number).map(|text| file.write(text));
                written.extend(text.into_iter().flatten());
            }
            _ => written.push(token),
        }
    }
    written
}

fn count(value: usize) -> Dynamic {
    INT::try_from(value).unwrap_or(INT::MAX).into()
}

fn position(value: &Dynamic) -> Result<usize, &'static str> {
    usize::try_from(whole_number(value)?).map_err(|_| COUNT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_becomes_its_text() {
        let tokens = [
            TextToken::Letter(1),
            TextToken::Variable(1),
            TextToken::Variable(7),
        ];
        let file = TextFile {
            letters: ["a", "b", "c"].map(str::to_owned).into(),
            ..TextFile::default()
        };
        let variables = BTreeMap::from([(1, "ca".to_owned())]);
        let written = filled(&file, &tokens, &variables);
        assert_eq!(written, [1, 2, 0].map(TextToken::Letter));
    }
}
