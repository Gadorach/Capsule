use capsule_network::fingerprint::Fingerprint;
use capsule_network::service::{PlayerRequest, TournamentName};

/// What the player has asked the server, which has to know what the battles of this computer are made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ContestRequest {
    /// Somebody to play a ranked battle with.
    Seek,
    /// A place in a tournament.
    Enter(TournamentName),
}

impl ContestRequest {
    /// What is said to the server.
    pub(super) fn with(self, fingerprint: Fingerprint) -> PlayerRequest {
        let fingerprint = Box::new(fingerprint);
        match self {
            Self::Seek => PlayerRequest::Seek(fingerprint),
            Self::Enter(name) => PlayerRequest::Enter { name, fingerprint },
        }
    }
}
