use capsule_network::account::PublicKey;
use serde::{Deserialize, Serialize};

use super::TournamentStage;

/// A tournament, whose matches go on when the server starts again.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StoredTournament {
    /// Those who have entered, in the order they came.
    pub entrants: Vec<PublicKey>,
    /// Where it is.
    pub stage: TournamentStage,
}
