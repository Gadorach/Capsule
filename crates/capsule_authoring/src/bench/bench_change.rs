use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use toml::{Table, Value};

use capsule_content::place::FieldPlace;

/// Something that is done to the definitions of a mod.
#[derive(Debug, Clone, PartialEq)]
pub enum BenchChange {
    /// Puts a value at a place.
    Set {
        /// The definition.
        key: DefinitionKey,
        /// The place.
        place: FieldPlace,
        /// The value.
        value: Value,
    },
    /// Takes the value of a place away.
    Take {
        /// The definition.
        key: DefinitionKey,
        /// The place.
        place: FieldPlace,
    },
    /// Puts back the value that a place has without the mod.
    Reset {
        /// The definition.
        key: DefinitionKey,
        /// The place.
        place: FieldPlace,
    },
    /// Puts an item in a list, those from its position on being moved by one.
    Insert {
        /// The definition.
        key: DefinitionKey,
        /// The place of the new item.
        place: FieldPlace,
        /// The item.
        value: Value,
    },
    /// Moves an item in its list.
    Move {
        /// The definition.
        key: DefinitionKey,
        /// The place of the item.
        place: FieldPlace,
        /// Its new position.
        to: usize,
    },
    /// Adds a definition, or puts another one in the place of the one the mod has.
    Create {
        /// The definition.
        key: DefinitionKey,
        /// The one it is a copy of, if there is one.
        base: Option<DefinitionId>,
        /// What it has besides.
        table: Table,
    },
    /// Forgets everything that the mod says of a definition.
    Forget {
        /// The definition.
        key: DefinitionKey,
    },
    /// Takes a definition away.
    Remove {
        /// The definition.
        key: DefinitionKey,
    },
}

impl BenchChange {
    /// The definition that changes.
    #[must_use]
    pub const fn key(&self) -> &DefinitionKey {
        match self {
            Self::Set { key, .. }
            | Self::Take { key, .. }
            | Self::Reset { key, .. }
            | Self::Insert { key, .. }
            | Self::Move { key, .. }
            | Self::Create { key, .. }
            | Self::Forget { key }
            | Self::Remove { key } => key,
        }
    }

    /// The place that changes, or nothing when it is the whole definition.
    #[must_use]
    pub const fn place(&self) -> Option<&FieldPlace> {
        match self {
            Self::Set { place, .. }
            | Self::Take { place, .. }
            | Self::Reset { place, .. }
            | Self::Insert { place, .. }
            | Self::Move { place, .. } => Some(place),
            Self::Create { .. } | Self::Forget { .. } | Self::Remove { .. } => None,
        }
    }

    /// The place that gets another value again and again while somebody looks for the right one.
    pub(super) const fn adjusted_place(&self) -> Option<&FieldPlace> {
        match self {
            Self::Set { place, .. } => Some(place),
            _ => None,
        }
    }
}
