use serde::{Deserialize, Serialize};

use super::SoundName;

/// A short sound that is heard again and again as long as something goes on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepeatedSound {
    /// What is heard.
    pub name: SoundName,
    /// Ticks from one time to the next one.
    pub ticks: u32,
}
