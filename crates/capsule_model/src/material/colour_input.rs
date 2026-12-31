use serde::{Deserialize, Serialize};

/// A value of the colour equation of a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColourInput {
    /// Black.
    Zero,
    /// Half grey.
    Half,
    /// White.
    One,
    /// The colour of the texture.
    Texture,
    /// The opacity of the texture, in every channel.
    TextureAlpha,
    /// The constant of the equation.
    Constant,
    /// The first register of the equation.
    FirstRegister,
    /// The second register of the equation.
    SecondRegister,
}

impl ColourInput {
    const CODES: [(u8, Self); 8] = [
        (0x08, Self::Texture),
        (0x09, Self::TextureAlpha),
        (0x0c, Self::One),
        (0x0d, Self::Half),
        (0x0f, Self::Zero),
        (0x80, Self::Constant),
        (0x85, Self::FirstRegister),
        (0x87, Self::SecondRegister),
    ];

    /// The input an original file means, if it is a known one.
    pub(super) fn from_code(code: u8) -> Option<Self> {
        let known = Self::CODES.iter().find(|(own, _)| *own == code);
        known.map(|(_, input)| *input)
    }

    /// What an original file writes for it.
    pub(super) fn code(self) -> u8 {
        let known = Self::CODES.iter().find(|(_, own)| *own == self);
        known.map(|(code, _)| *code).unwrap_or_default()
    }
}
