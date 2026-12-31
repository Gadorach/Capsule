use serde::{Deserialize, Serialize};

/// When an effect appears again, as long as a unit goes on making it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectReturn {
    /// Ticks after the previous one.
    pub ticks: f32,
    /// Distance from the previous one that brings another one before that, for a unit as large as the usual one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f32>,
    /// Ticks before the first one, once the unit starts to make it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<f32>,
}
