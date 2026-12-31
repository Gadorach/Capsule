use serde::{Deserialize, Serialize};

/// The layer something is on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayerPlace {
    /// One that the script makes, by its rank among them from 0.
    OfScript(usize),
    /// One of the contents, by its name.
    Added(String),
}
