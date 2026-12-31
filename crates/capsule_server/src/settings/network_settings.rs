use serde::{Deserialize, Serialize};

/// How the computers of the players find the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    /// The relays that lead to it.
    pub relays: Vec<String>,
    /// The directory that tells through which relay it is found.
    pub directory: String,
}
