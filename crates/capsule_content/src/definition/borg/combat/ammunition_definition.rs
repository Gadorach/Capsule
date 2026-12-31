use serde::{Deserialize, Serialize};

use super::Reload;

/// What a borg can shoot before it has to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmmunitionDefinition {
    /// Shots the borg starts with.
    pub initial: u32,
    /// Most shots it keeps.
    pub maximum: u32,
    /// How the shots come back.
    pub reload: Reload,
    /// Ticks that takes.
    pub reload_ticks: u32,
}
