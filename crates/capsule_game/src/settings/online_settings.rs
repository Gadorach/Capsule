use capsule_content::definition::{ServiceDefinition, ServiceServer};
use serde::{Deserialize, Serialize};

/// Where the player meets the others, instead of where everybody does.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineSettings {
    /// Relays to use instead of the usual ones, none at all keeping the player away from the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relays: Option<Vec<String>>,
    /// Directory of the names to use instead of the usual one, which does not know the usual server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// Server that keeps the accounts to use instead of the usual one, an empty key doing without any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<ServiceServer>,
}

impl OnlineSettings {
    /// The server that keeps the accounts, if there is one where the player meets the others.
    #[must_use]
    pub fn server<'a>(&'a self, service: &'a ServiceDefinition) -> Option<&'a ServiceServer> {
        let usual = service.server.as_ref().filter(|_| self.directory.is_none());
        self.server.as_ref().or(usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(key: &str) -> ServiceServer {
        ServiceServer {
            key: key.to_owned(),
            places: Vec::new(),
        }
    }

    #[test]
    fn another_directory_does_not_know_the_usual_server() {
        let service: ServiceDefinition = toml::from_str(
            r#"
            screen = "friends"
            first = "games"
            text_length = 40
            elsewhere = "menus"
            server = { key = "usual" }
            "#,
        )
        .expect("a service");
        let usual = OnlineSettings::default();
        assert_eq!(usual.server(&service), Some(&server("usual")));
        let elsewhere = OnlineSettings {
            directory: Some("https://names.example".to_owned()),
            ..OnlineSettings::default()
        };
        assert_eq!(elsewhere.server(&service), None);
        let chosen = OnlineSettings {
            server: Some(server("chosen")),
            ..elsewhere
        };
        assert_eq!(chosen.server(&service), Some(&server("chosen")));
    }
}
