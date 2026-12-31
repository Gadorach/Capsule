use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// Where something the player chooses leads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ScreenGoal {
    /// Another screen takes the place of this one.
    Open {
        /// The screen.
        screen: DefinitionId,
        /// What it is given.
        #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
        arguments: toml::Table,
    },
    /// Another screen comes, and this one goes on once it closes.
    Visit {
        /// The screen.
        screen: DefinitionId,
        /// What it is given.
        #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
        arguments: toml::Table,
    },
    /// The screen before this one goes on.
    Close,
    /// The game ends.
    Quit,
}

impl ScreenGoal {
    /// The screen it leads to, if it is another one.
    #[must_use]
    pub const fn screen(&self) -> Option<&DefinitionId> {
        match self {
            Self::Open { screen, .. } | Self::Visit { screen, .. } => Some(screen),
            Self::Close | Self::Quit => None,
        }
    }
}
