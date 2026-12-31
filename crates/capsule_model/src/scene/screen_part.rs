use glam::Vec2;

/// A rectangle of the screen, in shares of its width and of its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenPart {
    /// Its upper left corner, X to the right and Y downwards.
    pub corner: Vec2,
    /// Its width and its height.
    pub size: Vec2,
}

impl ScreenPart {
    /// The whole screen.
    pub const WHOLE: Self = Self {
        corner: Vec2::ZERO,
        size: Vec2::ONE,
    };

    /// How many times as wide as high the part is on a screen of a shape.
    #[must_use]
    pub fn aspect_ratio(&self, screen_aspect_ratio: f32) -> f32 {
        screen_aspect_ratio * self.size.x / self.size.y
    }

    /// The left, the top, the width and the height of the part on a picture, in whole pixels.
    #[must_use]
    pub fn pixels(&self, picture: [u32; 2]) -> [u32; 4] {
        let picture = Vec2::from(picture.map(|length| length as f32));
        let start = (self.corner * picture).round().clamp(Vec2::ZERO, picture);
        let end = ((self.corner + self.size) * picture)
            .round()
            .clamp(start, picture);
        let size = end - start;
        [start.x, start.y, size.x, size.y].map(|length| length as u32)
    }
}

impl Default for ScreenPart {
    fn default() -> Self {
        Self::WHOLE
    }
}

impl From<[f32; 4]> for ScreenPart {
    fn from([left, top, width, height]: [f32; 4]) -> Self {
        Self {
            corner: Vec2::new(left, top),
            size: Vec2::new(width, height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_halves_cover_a_picture_of_any_height() {
        let halves = [0.0, 0.5].map(|top| ScreenPart::from([0.0, top, 1.0, 0.5]).pixels([640, 481]));
        assert_eq!(halves, [[0, 0, 640, 241], [0, 241, 640, 240]]);
    }

    #[test]
    fn a_half_is_twice_as_wide() {
        let half = ScreenPart::from([0.0, 0.0, 1.0, 0.5]);
        assert!((half.aspect_ratio(1.5) - 3.0).abs() < f32::EPSILON);
        assert_eq!(ScreenPart::WHOLE.pixels([64, 48]), [0, 0, 64, 48]);
    }
}
