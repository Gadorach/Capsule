use serde::{Deserialize, Serialize};

use crate::asset::AssetName;

/// A film.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilmDefinition {
    /// An MPEG-1 program stream, whose sound is ADX.
    pub file: AssetName,
}
