use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::asset::AssetReference;

/// The picture of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureDefinition {
    /// Its shape.
    shape: PictureShape,
    /// Whether the edges of the textures that have holes, such as letters, are drawn again, finer than their pixels.
    #[serde(default)]
    pub redraws_edges: bool,
    /// Network that makes the textures larger once they are seen, or nothing to keep them as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enlargement: Option<AssetReference>,
}

/// Width and height of the shape of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum PictureShape {
    /// Always the same, such as 4 and 3.
    Fixed([NonZeroU32; 2]),
    /// The one of something else.
    Followed(FollowedShape),
}

/// What a picture can take its shape from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FollowedShape {
    /// The window, which it covers.
    Window,
}

impl PictureDefinition {
    /// Shape of the original.
    pub const ORIGINAL_SHAPE: [u32; 2] = [4, 3];
    /// Name of the picture the players see.
    pub(crate) const NAME: &str = "game";

    /// Width and height of its shape in a window.
    #[must_use]
    pub fn shape_in(&self, window: [u32; 2]) -> [u32; 2] {
        match self.shape {
            PictureShape::Fixed(shape) => shape.map(NonZeroU32::get),
            PictureShape::Followed(FollowedShape::Window) => window.map(|length| length.max(1)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_its_own_shape_or_the_one_of_the_window() {
        let shape = |text| {
            let picture = toml::from_str::<PictureDefinition>(text);
            picture.map(|picture| picture.shape_in([1200, 0]))
        };
        assert_eq!(shape("shape = [21, 9]"), Ok([21, 9]));
        assert_eq!(shape("shape = \"window\""), Ok([1200, 1]));
        assert!(shape("shape = [16, 0]").is_err());
        assert!(shape("shape = \"screen\"").is_err());
    }
}
