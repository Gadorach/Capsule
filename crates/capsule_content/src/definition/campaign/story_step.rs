use serde::{Deserialize, Serialize};

/// Something that happens in a scene of the campaign.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryStep {
    /// Name of what happens, which the scripts of the campaign know.
    pub act: String,
    /// What it needs.
    #[serde(flatten)]
    pub values: toml::Table,
}
