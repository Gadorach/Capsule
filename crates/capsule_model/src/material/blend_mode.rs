use serde::{Deserialize, Serialize};

/// How a surface mixes with what is already on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// The surface hides what is behind it.
    #[default]
    Opaque,
    /// The surface is mixed according to its alpha.
    Alpha,
    /// The surface is added to what is behind it, according to its alpha.
    Additive,
    /// The surface is added to what is behind it, whatever its alpha.
    Sum,
    /// What is behind is multiplied by the surface.
    Multiply,
    /// What is behind is multiplied by the surface, then what the alpha leaves of it is added.
    MultiplyAlpha,
    /// The surface only hides what is behind it, according to its alpha.
    Shade,
    /// What is behind loses the share of it the surface has.
    Darken,
    /// The surface is taken away from what is behind it, whatever its alpha.
    Subtract,
    /// Each one is weakened by the other before they are added.
    Exclusion,
    /// The surface is not seen, but may still hide what is drawn behind it later.
    Unseen,
}

impl BlendMode {
    /// Every way to mix.
    pub const ALL: [Self; 11] = [
        Self::Opaque,
        Self::Alpha,
        Self::Additive,
        Self::Sum,
        Self::Multiply,
        Self::MultiplyAlpha,
        Self::Shade,
        Self::Darken,
        Self::Subtract,
        Self::Exclusion,
        Self::Unseen,
    ];
}
