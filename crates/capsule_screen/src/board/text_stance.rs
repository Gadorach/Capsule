use std::str::FromStr;

use thiserror::Error;

/// How a text stands in its layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextStance {
    /// Over the actors, as if the layer were flat, from the upper left corner of the first letter.
    #[default]
    Flat,
    /// Among the actors, facing the Z axis, from the middle of the first letter.
    Upright,
    /// Among the actors, on the ground, from the middle of the first letter.
    Lying,
}

/// The text is not the name of a stance.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not one of: {names}", names = TextStance::NAMES.map(|(name, _)| name).join(", "))]
pub struct UnknownStance {
    /// The rejected text.
    pub text: String,
}

impl TextStance {
    /// Every stance with its name.
    pub const NAMES: [(&'static str, Self); 3] = [
        ("flat", Self::Flat),
        ("upright", Self::Upright),
        ("lying", Self::Lying),
    ];
}

impl FromStr for TextStance {
    type Err = UnknownStance;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::NAMES
            .into_iter()
            .find_map(|(name, stance)| (name == text).then_some(stance))
            .ok_or_else(|| UnknownStance {
                text: text.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stances_have_names() {
        assert_eq!("lying".parse(), Ok(TextStance::Lying));
        assert!("asleep".parse::<TextStance>().is_err());
    }
}
