use std::net::Ipv4Addr;
use std::time::Duration;

use iroh::address_lookup::{PkarrPublisher, PkarrResolver};
use iroh::endpoint::{IdleTimeout, PortmapperConfig, QuicTransportConfig, VarInt, presets};
use iroh::{Endpoint, RelayMode, SecretKey};

use super::LinkError;
use crate::meeting::MeetingPlace;

/// What tells the connections of the game from others, its end being the version of the messages.
pub const PROTOCOL: &[u8] = crate::message::PEER_PROTOCOL;
/// Milliseconds another computer says nothing before it is taken as gone.
pub const SILENCE_TIME: u32 = 6_000;
/// Time after which a computer hears from another one even when there is nothing to say.
const LIVELY_TIME: Duration = Duration::from_secs(2);

/// How a computer talks to the others.
#[derive(Debug)]
pub struct EndpointPlan<'a> {
    /// What the others know it by.
    pub key: SecretKey,
    /// How they find it.
    pub meeting: &'a MeetingPlace,
    /// What tells its connections from others, one for each way to talk that it knows.
    pub protocols: &'a [&'static [u8]],
    /// Milliseconds another computer says nothing before it is taken as gone.
    pub silence: u32,
    /// The port it listens to, or nothing for one that is free.
    pub port: Option<u16>,
    /// Whether the others find it by its key, which a computer that only goes to them does not need.
    pub is_listed: bool,
}

/// What a computer talks to the others with, who know it by its key.
///
/// The computers go through a relay first, then find by themselves a way that goes from one to the other.
///
/// # Errors
/// Fails when the system gives nothing to talk with.
pub async fn open(plan: EndpointPlan<'_>) -> Result<Endpoint, LinkError> {
    let EndpointPlan {
        key,
        meeting,
        protocols,
        silence,
        port,
        is_listed,
    } = plan;
    let directory = meeting.directory();
    let endpoint = Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .alpns(protocols.iter().map(|protocol| protocol.to_vec()).collect())
        .relay_mode(RelayMode::custom(meeting.relays().iter().cloned()))
        .address_lookup(PkarrResolver::builder(directory.clone()))
        .transport_config(lively(silence));
    let endpoint = if is_listed {
        endpoint.address_lookup(PkarrPublisher::builder(directory.clone()))
    } else {
        endpoint
    };
    let endpoint = if meeting.is_local() {
        // Nobody comes from outside, and the system would ask the player whether anybody may.
        let own = endpoint.clear_ip_transports();
        let own = own.bind_addr((Ipv4Addr::LOCALHOST, port.unwrap_or_default()));
        let own = own.map_err(LinkError::Address)?;
        own.portmapper_config(PortmapperConfig::Disabled)
    } else if let Some(port) = port {
        let own = endpoint.bind_addr((Ipv4Addr::UNSPECIFIED, port));
        own.map_err(LinkError::Address)?
    } else {
        endpoint
    };
    let bound = endpoint.bind().await;
    bound.map_err(|error| LinkError::Endpoint(Box::new(error)))
}

/// Keeps a connection as long as the other computer is not silent for some milliseconds.
pub fn lively(silence: u32) -> QuicTransportConfig {
    QuicTransportConfig::builder()
        .max_idle_timeout(Some(IdleTimeout::from(VarInt::from_u32(silence))))
        .keep_alive_interval(LIVELY_TIME)
        .build()
}
