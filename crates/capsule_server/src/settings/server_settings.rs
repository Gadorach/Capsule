use serde::{Deserialize, Serialize};

use super::{NetworkSettings, Patience, RankingSettings, UpdateSettings};

/// Everything that the owner of the server chooses, apart from the tournaments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerSettings {
    /// How the players find the server.
    pub network: NetworkSettings,
    /// How the ranking is made.
    pub ranking: RankingSettings,
    /// How long everybody waits.
    pub patience: Patience,
    /// How the releases of the game are given.
    #[serde(default)]
    pub updates: UpdateSettings,
}

impl ServerSettings {
    /// What the server writes the first time.
    pub const USUAL: &str = include_str!("../../settings/server.toml");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_the_first_time_can_be_read() {
        let settings: ServerSettings = toml::from_str(ServerSettings::USUAL).expect("the usual settings");
        assert!(!settings.network.relays.is_empty());
        assert!(settings.patience.battle(0) < settings.patience.battle(300));
        assert_eq!(settings.updates, UpdateSettings::default());
    }
}
