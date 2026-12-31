use capsule_content::definition::common::DefinitionId;
use serde::Deserialize;

/// How words are written.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lettering {
    /// Name of what tells their letters.
    pub style: DefinitionId,
    /// How much larger they are than it tells.
    pub size: f32,
}
