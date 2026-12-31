use serde::{Deserialize, Serialize};

/// Downloads at once for an owner who has not chosen anything.
const USUAL_DOWNLOADS: usize = 6;
/// Kilobytes that each of them takes in a second then.
const USUAL_SPEED: u32 = 4000;

/// How the server gives the releases of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSettings {
    /// Most downloads at once, the next ones waiting for their turn.
    pub downloads: usize,
    /// Most kilobytes that each of them takes in a second.
    pub speed: u32,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            downloads: USUAL_DOWNLOADS,
            speed: USUAL_SPEED,
        }
    }
}
