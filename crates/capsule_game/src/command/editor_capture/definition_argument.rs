use std::num::ParseIntError;
use std::str::FromStr;

use capsule_content::definition::common::{DefinitionId, InvalidDefinitionId};
use capsule_content::definition::{DefinitionKind, UnknownDefinitionKind};
use capsule_content::layer::DefinitionKey;
use thiserror::Error;

const KIND_SEPARATOR: char = '/';
const PAGE_SEPARATOR: char = ':';

/// The text does not say which definition is meant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InvalidDefinitionArgument {
    /// The text has no kind.
    #[error("the kind of the definition is missing")]
    MissingKind,
    /// The kind does not exist.
    #[error(transparent)]
    Kind(#[from] UnknownDefinitionKind),
    /// No definition can have the name.
    #[error(transparent)]
    Id(#[from] InvalidDefinitionId),
    /// The page is not a whole number.
    #[error("`{text}` is not a page")]
    Page {
        /// The rejected text.
        text: String,
        /// The failure.
        #[source]
        source: ParseIntError,
    },
}

/// A page of a definition, written as `missions/mission_005:2`, or as `missions/mission_005` for the first one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefinitionArgument {
    /// The definition.
    pub key: DefinitionKey,
    /// Position of the page.
    pub page: usize,
}

impl FromStr for DefinitionArgument {
    type Err = InvalidDefinitionArgument;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (key, page) = text.split_once(PAGE_SEPARATOR).unwrap_or((text, "0"));
        let (kind, id) = key
            .split_once(KIND_SEPARATOR)
            .ok_or(InvalidDefinitionArgument::MissingKind)?;
        Ok(Self {
            key: DefinitionKey {
                kind: kind.parse::<DefinitionKind>()?,
                id: id.parse::<DefinitionId>()?,
            },
            page: page.parse().map_err(|source| InvalidDefinitionArgument::Page {
                text: page.to_owned(),
                source,
            })?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_named_by_its_definition_and_its_position() {
        let page = |text: &str| text.parse::<DefinitionArgument>();
        let mission = page("missions/mission_005:2").expect("a page");
        assert_eq!((mission.key.kind, mission.page), (DefinitionKind::Mission, 2));
        assert_eq!(mission.key.id.as_str(), "mission_005");
        assert_eq!(page("borgs/pl0615").map(|borg| borg.page), Ok(0));
        assert_eq!(page("pl0615"), Err(InvalidDefinitionArgument::MissingKind));
        assert!(matches!(
            page("things/one"),
            Err(InvalidDefinitionArgument::Kind(_))
        ));
        assert!(matches!(
            page("borgs/pl0615:x"),
            Err(InvalidDefinitionArgument::Page { .. })
        ));
    }
}
