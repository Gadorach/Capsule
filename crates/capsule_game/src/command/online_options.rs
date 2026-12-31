use capsule_content::definition::ServiceServer;
use clap::Args;

use crate::settings::OnlineSettings;

/// How the player is online.
#[derive(Debug, Clone, Args)]
pub struct OnlineOptions {
    /// Relays to use instead of the usual ones, an empty address keeping the player away from the others.
    #[arg(long, env = "CAPSULE_RELAY", value_name = "ADDRESS", value_delimiter = ',')]
    pub relay: Option<Vec<String>>,
    /// Directory of the names to use instead of the usual one, which does not know the usual server.
    #[arg(long, env = "CAPSULE_DIRECTORY", value_name = "ADDRESS")]
    pub directory: Option<String>,
    /// Key of the server to use instead of the usual one, an empty key doing without any.
    #[arg(long, env = "CAPSULE_SERVER", value_name = "KEY")]
    pub server: Option<String>,
    /// Addresses of this server, which is found through the relays otherwise.
    #[arg(
        long,
        env = "CAPSULE_SERVER_PLACE",
        value_name = "ADDRESS",
        value_delimiter = ',',
        requires = "server"
    )]
    pub server_place: Vec<String>,
}

impl OnlineOptions {
    /// Where the player meets the others, the settings coming after the command line.
    pub fn choice(&self, settings: &OnlineSettings) -> OnlineSettings {
        let Self {
            relay,
            directory,
            server,
            server_place,
        } = self.clone();
        let server = server.map(|key| ServiceServer {
            key,
            places: server_place,
        });
        OnlineSettings {
            relays: relay.or_else(|| settings.relays.clone()),
            directory: directory.or_else(|| settings.directory.clone()),
            server: server.or_else(|| settings.server.clone()),
        }
    }
}
