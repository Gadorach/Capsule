use serde::{Deserialize, Serialize};

/// The part of a recording that is played again and again.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepeatedPart {
    /// Seconds before it.
    #[serde(default)]
    pub start: f64,
    /// Seconds before its end, or nothing to go on to the end of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
}
