use std::num::ParseIntError;
use std::str::FromStr;

use capsule_content::definition::common::InvalidDefinitionId;
use thiserror::Error;

use crate::battle::{PLAYER_TEAM, UnitChoice};

/// Level of a borg that has not fought yet.
const FIRST_LEVEL: i32 = 1;
/// Most fields of the text.
const FIELD_COUNT: usize = 3;

const SEPARATOR: char = ':';

/// The text does not say which borg takes part.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InvalidUnitArgument {
    /// The borg cannot exist.
    #[error(transparent)]
    Borg(#[from] InvalidDefinitionId),
    /// The level is not a whole number.
    #[error("`{text}` is not a level")]
    Level {
        /// The rejected text.
        text: String,
        /// The failure.
        #[source]
        source: ParseIntError,
    },
}

/// A borg, its colour and its level from 1, written as `pl0000`, `pl0000:gold` or `pl0000:gold:3`.
///
/// The levels that no battle gives can be asked for too, such as `pl0000:gold:-127`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitArgument(pub UnitChoice);

impl FromStr for UnitArgument {
    type Err = InvalidUnitArgument;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut fields = text.splitn(FIELD_COUNT, SEPARATOR);
        let borg = fields.next().unwrap_or_default().parse()?;
        let colour = fields.next().filter(|colour| !colour.is_empty());
        let level = fields.next().map_or(Ok(FIRST_LEVEL), |text| {
            text.parse::<i32>().map_err(|source| InvalidUnitArgument::Level {
                text: text.to_owned(),
                source,
            })
        })?;
        Ok(Self(UnitChoice {
            colour: colour.map(str::to_owned),
            level: level.saturating_sub(FIRST_LEVEL),
            ..UnitChoice::new(borg, PLAYER_TEAM)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_and_the_level_are_optional() {
        let UnitArgument(unit) = "pl0000:gold".parse().expect("a valid unit");
        assert_eq!(unit.colour.as_deref(), Some("gold"));
        let UnitArgument(unit) = "pl0000".parse().expect("a valid unit");
        assert_eq!((unit.colour, unit.level), (None, 0));
        let UnitArgument(unit) = "pl0000::4".parse().expect("a valid unit");
        assert_eq!((unit.colour, unit.level), (None, 3));
        let UnitArgument(unit) = "pl0000::-127".parse().expect("a valid unit");
        assert_eq!(unit.level, -128);
        assert!("pl0000:gold:first".parse::<UnitArgument>().is_err());
        assert!("PL".parse::<UnitArgument>().is_err());
    }
}
