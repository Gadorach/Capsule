use serde::{Deserialize, Serialize};

/// What a texture shows outside its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureWrap {
    /// The edge pixels are stretched.
    Clamp,
    /// The texture is repeated.
    #[default]
    Repeat,
    /// The texture is repeated, mirrored every other time.
    Mirror,
}

const CLAMP: u32 = 0;
const MIRROR: u32 = 2;

impl From<u32> for TextureWrap {
    fn from(mode: u32) -> Self {
        match mode {
            CLAMP => Self::Clamp,
            MIRROR => Self::Mirror,
            _ => Self::Repeat,
        }
    }
}
