use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, LocalisedText};

/// Where the players of several computers find each other, and what they play together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceDefinition {
    /// Addresses of the relays the computers of the players go through until they reach each other, or nothing to keep everybody apart.
    #[serde(default)]
    pub relays: Vec<String>,
    /// Address of the directory that tells who has which name, which holds signed records of the domain name system.
    #[serde(default)]
    pub directory: String,
    /// The server that keeps the names instead of the directory, with the ranking and the tournaments, if there is one.
    #[serde(default)]
    pub server: Option<ServiceServer>,
    /// The screen where the player finds their friends, on which a player waits for the others.
    pub screen: DefinitionId,
    /// The first screen of the game that a party shares.
    pub first: DefinitionId,
    /// What that game shows instead of other screens.
    #[serde(default)]
    pub instead: BTreeMap<DefinitionId, DefinitionId>,
    /// The first screen of the game of two players whose battle counts for the server, if there is one.
    #[serde(default)]
    pub contest: Option<DefinitionId>,
    /// The screens that can be opened again without the player losing anything, on which the content takes what the service gives.
    #[serde(default)]
    pub quiet: BTreeSet<DefinitionId>,
    /// The parts of the save of each player that the others need.
    #[serde(default)]
    pub shares: Vec<String>,
    /// Letters that every text counts for while it is written little by little, for players who do not read the same ones.
    pub text_length: usize,
    /// What the friends of a player are told, by the name it has between the computers.
    #[serde(default)]
    pub activities: BTreeMap<DefinitionId, ServiceActivity>,
    /// The activity of a player who is on no screen of the others.
    pub elsewhere: DefinitionId,
}

/// A server that every computer finds by its key, wherever it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceServer {
    /// What proves that it is the right one.
    pub key: String,
    /// Addresses it can be reached at sooner than through the relays.
    #[serde(default)]
    pub places: Vec<String>,
}

/// Something that a player does, as far as their friends are concerned.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServiceActivity {
    /// What the friends read.
    pub name: LocalisedText,
    /// The screens of it, some of which only come with a mod.
    pub screens: BTreeSet<DefinitionId>,
    /// How many players of a party can play it, those who come late taking it up from the last screen, or 0 when nobody can come late.
    pub seats: u8,
}

impl ServiceDefinition {
    /// The activity of a player who is on a screen, or on none.
    #[must_use]
    pub fn activity(&self, screen: Option<&DefinitionId>) -> &DefinitionId {
        let found = screen.and_then(|screen| self.known_activity(screen));
        found.map_or(&self.elsewhere, |(name, _)| name)
    }

    /// How many players of a party can play what a screen belongs to, or 0 when nobody can come late.
    #[must_use]
    pub fn seats(&self, screen: &DefinitionId) -> u8 {
        self.known_activity(screen)
            .map_or(0, |(_, activity)| activity.seats)
    }

    fn known_activity(&self, screen: &DefinitionId) -> Option<(&DefinitionId, &ServiceActivity)> {
        let mut activities = self.activities.iter();
        activities.find(|(_, activity)| activity.screens.contains(screen))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_tells_what_the_player_does() {
        let service: ServiceDefinition = toml::from_str(
            r#"
            screen = "friends"
            first = "games"
            text_length = 40
            elsewhere = "menus"
            [activities.story]
            screens = ["campaign", "campaign_battle"]
            seats = 4
            "#,
        )
        .expect("a service");
        let id = |name: &str| name.parse::<DefinitionId>().expect("a valid name");
        assert_eq!(service.activity(Some(&id("campaign"))), &id("story"));
        assert_eq!(service.activity(Some(&id("title"))), &id("menus"));
        assert_eq!(service.activity(None), &id("menus"));
        assert_eq!(service.seats(&id("campaign_battle")), 4);
        assert_eq!(service.seats(&id("title")), 0);
        assert!(service.relays.is_empty());
        assert!(service.server.is_none() && service.contest.is_none());
    }
}
