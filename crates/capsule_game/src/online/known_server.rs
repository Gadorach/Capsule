use capsule_content::definition::{ServiceDefinition, ServiceServer};
use capsule_network::meeting::MeetingPlace;
use capsule_network::service::ServerAddress;
use tracing::warn;

use crate::settings::OnlineSettings;

/// Where the player meets the others, unless they do not or one of the addresses is wrong.
pub fn meeting_place(choice: &OnlineSettings, service: &ServiceDefinition) -> Option<MeetingPlace> {
    let relays = choice.relays.as_ref().unwrap_or(&service.relays).iter();
    let relays: Vec<_> = relays
        .map(|relay| relay.trim())
        .filter(|relay| !relay.is_empty())
        .collect();
    if relays.is_empty() {
        return None;
    }
    let directory = choice.directory.as_deref().unwrap_or(&service.directory);
    let place = MeetingPlace::new(&relays, directory);
    let place = place.inspect_err(|error| warn!("nobody can meet: {:#}", anyhow::Error::from(error.clone())));
    place.ok()
}

/// The server that keeps the accounts, unless there is none or its key is wrong.
pub fn server_address(server: &ServiceServer) -> Option<ServerAddress> {
    if server.key.trim().is_empty() {
        return None;
    }
    let address = ServerAddress::new(server.key.trim(), &server.places);
    let address = address.inspect_err(|error| {
        warn!(
            "nothing is known of the server: {:#}",
            anyhow::Error::from(error.clone())
        );
    });
    address.ok()
}
