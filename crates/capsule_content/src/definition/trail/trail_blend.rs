use capsule_model::material::BlendMode;
use serde::{Deserialize, Serialize};

/// How a trail is mixed with what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrailBlend {
    /// According to its opacity.
    Alpha,
    /// Added, according to its opacity.
    #[default]
    Additive,
    /// Taken away, whatever its opacity.
    Subtract,
}

impl From<TrailBlend> for BlendMode {
    fn from(blend: TrailBlend) -> Self {
        match blend {
            TrailBlend::Alpha => Self::Alpha,
            TrailBlend::Additive => Self::Additive,
            TrailBlend::Subtract => Self::Subtract,
        }
    }
}
