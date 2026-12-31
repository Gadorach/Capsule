use serde::{Deserialize, Serialize};

/// Which side of a surface is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceCulling {
    /// Both sides are drawn.
    #[default]
    None,
    /// The front is left out.
    Front,
    /// The back is left out.
    Back,
}
