use std::str::FromStr;

use thiserror::Error;

/// What the cameras of a battle show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BattleShot {
    /// What each player looks at.
    #[default]
    Players,
    /// The victim of the last blow, on the whole screen.
    Blow,
    /// The one who has struck the last blow, on the whole screen.
    Striker,
    /// Each unit from all around, the ones of the winners showing that they have won.
    Units,
    /// One unit after the other, on the whole screen, while nobody plays.
    Roving,
}

/// The text is not the name of a shot.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not one of: {names}", names = BattleShot::NAMES.map(|(name, _)| name).join(", "))]
pub struct UnknownShot {
    /// The rejected text.
    pub text: String,
}

impl BattleShot {
    /// Every shot with its name.
    pub const NAMES: [(&'static str, Self); 5] = [
        ("players", Self::Players),
        ("blow", Self::Blow),
        ("striker", Self::Striker),
        ("units", Self::Units),
        ("roving", Self::Roving),
    ];
}

impl FromStr for BattleShot {
    type Err = UnknownShot;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::NAMES
            .into_iter()
            .find_map(|(name, shot)| (name == text).then_some(shot))
            .ok_or_else(|| UnknownShot {
                text: text.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_have_names() {
        assert_eq!("striker".parse(), Ok(BattleShot::Striker));
        assert!("crowd".parse::<BattleShot>().is_err());
    }
}
