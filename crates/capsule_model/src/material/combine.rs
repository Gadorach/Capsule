use serde::{Deserialize, Serialize};

/// How a texture's colour joins the colour below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourCombine {
    /// The colour below is kept.
    Keep,
    /// The texture shows where its alpha says so.
    AlphaMask,
    /// Each channel of the texture mixes its own channel.
    ChannelMask,
    /// The texture is mixed by the layer's fixed amount.
    Blend,
    /// The two are multiplied.
    #[default]
    Multiply,
    /// The texture hides the colour below.
    Replace,
    /// The two are added.
    Add,
    /// The texture is subtracted.
    Subtract,
}

impl From<u32> for ColourCombine {
    fn from(operation: u32) -> Self {
        match operation {
            1 => Self::AlphaMask,
            2 => Self::ChannelMask,
            3 => Self::Blend,
            4 => Self::Multiply,
            5 => Self::Replace,
            7 => Self::Add,
            8 => Self::Subtract,
            _ => Self::Keep,
        }
    }
}

/// How a texture's alpha joins the alpha below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlphaCombine {
    /// The alpha below is kept.
    #[default]
    Keep,
    /// The texture is mixed by its own alpha.
    AlphaMask,
    /// The texture is mixed by the layer's fixed amount.
    Blend,
    /// The two are multiplied.
    Multiply,
    /// The texture's alpha replaces the one below.
    Replace,
    /// The two are added.
    Add,
    /// The texture's alpha is subtracted.
    Subtract,
}

impl From<u32> for AlphaCombine {
    fn from(operation: u32) -> Self {
        match operation {
            1 => Self::AlphaMask,
            2 => Self::Blend,
            3 => Self::Multiply,
            4 => Self::Replace,
            6 => Self::Add,
            7 => Self::Subtract,
            _ => Self::Keep,
        }
    }
}
