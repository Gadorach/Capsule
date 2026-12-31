use glam::Vec2;
use serde::{Deserialize, Serialize};

/// A decoded texture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Rows from top to bottom, four bytes per pixel: red, green, blue, alpha.
    pub pixels: Vec<u8>,
    /// Width and height that what uses the picture counts, which are its own unless it takes the place of another one.
    pub grid: [u32; 2],
}

impl TextureImage {
    /// A picture that counts its own pixels.
    #[must_use]
    pub const fn new(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            pixels,
            grid: [width, height],
        }
    }

    /// The picture once it takes the place of another one, whatever both of their sizes are.
    #[must_use]
    pub const fn in_place_of(mut self, other: &Self) -> Self {
        self.grid = other.grid;
        self
    }

    /// Whether it has more pixels than what uses it counts, as a mod gives it.
    #[must_use]
    pub fn is_finer(&self) -> bool {
        let [width, height] = self.grid;
        self.width > width || self.height > height
    }

    /// Width and height that what uses the picture counts, in pixels.
    #[must_use]
    pub fn counted_size(&self) -> Vec2 {
        Vec2::from(self.grid.map(|length| length as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_replaces_another_one_is_counted_as_it() {
        let sharp = TextureImage::new(64, 32, Vec::new());
        assert_eq!(sharp.counted_size(), Vec2::new(64.0, 32.0));
        assert!(!sharp.is_finer());
        let sharp = sharp.in_place_of(&TextureImage::new(16, 8, Vec::new()));
        assert_eq!((sharp.width, sharp.height), (64, 32));
        assert!(sharp.is_finer());
        assert_eq!(sharp.counted_size(), Vec2::new(16.0, 8.0));
    }
}
