use capsule_network::link::{EndpointPlan, LinkError, open_endpoint};
use capsule_network::meeting::MeetingPlace;
use capsule_network::service::ServerAddress;
use iroh::{Endpoint, SecretKey};

/// Milliseconds the server says nothing before it is taken as gone.
const SILENCE_TIME: u32 = 20_000;

/// Where the releases come from.
#[derive(Debug, Clone)]
pub struct UpdateSource {
    /// How the server is found.
    pub meeting: MeetingPlace,
    /// The server, whose key proves that the releases are the right ones.
    pub server: ServerAddress,
}

impl UpdateSource {
    /// What talks to the server, which does not know who it is.
    pub(crate) async fn endpoint(&self) -> Result<Endpoint, LinkError> {
        let plan = EndpointPlan {
            key: SecretKey::generate(),
            meeting: &self.meeting,
            protocols: &[],
            silence: SILENCE_TIME,
            port: None,
            is_listed: false,
        };
        open_endpoint(plan).await
    }
}
