use glam::Vec2;

use super::ScreenPart;

/// How a part of a picture shows what is made for a picture of the original shape.
///
/// What the original shows is always whole there, with more around it when the shapes are different.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    /// Width of the part for a height of 1.
    pub aspect_ratio: f32,
    /// Width and height of what the part shows, 1 being those of what the original shows there.
    pub spread: Vec2,
}

impl Framing {
    /// Width of the pictures of the original for a height of 1.
    pub const ORIGINAL_ASPECT_RATIO: f32 = 4.0 / 3.0;

    /// A part of a picture that has some width for a height of 1.
    #[must_use]
    pub fn new(part: ScreenPart, picture_aspect_ratio: f32) -> Self {
        Self {
            aspect_ratio: part.aspect_ratio(picture_aspect_ratio),
            spread: spread_of(picture_aspect_ratio),
        }
    }

    /// A part that shows something made for a picture of its own, whatever the shape of the whole picture is.
    #[must_use]
    pub fn alone(part: ScreenPart, picture_aspect_ratio: f32) -> Self {
        let aspect_ratio = part.aspect_ratio(picture_aspect_ratio);
        Self {
            aspect_ratio,
            spread: spread_of(aspect_ratio),
        }
    }

    /// A part that shows something made for the whole picture, or for a picture of its own when it is alone.
    #[must_use]
    pub fn of(part: ScreenPart, is_alone: bool, picture_aspect_ratio: f32) -> Self {
        if is_alone {
            Self::alone(part, picture_aspect_ratio)
        } else {
            Self::new(part, picture_aspect_ratio)
        }
    }

    /// Corners of what is seen of something of the original shape that grows until it covers the part, from 0 to 1.
    #[must_use]
    pub fn seen_of_cover(&self) -> [Vec2; 2] {
        let share = self.spread / self.spread.max_element();
        [(Vec2::ONE - share) / 2.0, (Vec2::ONE + share) / 2.0]
    }
}

/// Width and height of what a picture of a shape shows, 1 being those of a picture of the original shape.
fn spread_of(aspect_ratio: f32) -> Vec2 {
    let wider = aspect_ratio / Framing::ORIGINAL_ASPECT_RATIO;
    Vec2::new(wider, wider.recip()).max(Vec2::ONE)
}

impl Default for Framing {
    fn default() -> Self {
        Self {
            aspect_ratio: Self::ORIGINAL_ASPECT_RATIO,
            spread: Vec2::ONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_another_shape_shows_more_on_two_sides() {
        let spread = |aspect_ratio| Framing::new(ScreenPart::WHOLE, aspect_ratio).spread;
        assert!(spread(8.0 / 3.0).abs_diff_eq(Vec2::new(2.0, 1.0), 1e-6));
        assert!(spread(2.0 / 3.0).abs_diff_eq(Vec2::new(1.0, 2.0), 1e-6));
        assert_eq!(Framing::new(ScreenPart::WHOLE, 4.0 / 3.0), Framing::default());
    }

    #[test]
    fn what_covers_a_picture_is_cut_on_two_sides() {
        let seen = |aspect_ratio| Framing::new(ScreenPart::WHOLE, aspect_ratio).seen_of_cover();
        assert_eq!(Framing::default().seen_of_cover(), [Vec2::ZERO, Vec2::ONE]);
        let [first, last] = seen(8.0 / 3.0);
        assert!(first.abs_diff_eq(Vec2::new(0.0, 0.25), 1e-6));
        assert!(last.abs_diff_eq(Vec2::new(1.0, 0.75), 1e-6));
        let [first, last] = seen(2.0 / 3.0);
        assert!(first.abs_diff_eq(Vec2::new(0.25, 0.0), 1e-6));
        assert!(last.abs_diff_eq(Vec2::new(0.75, 1.0), 1e-6));
    }

    #[test]
    fn the_parts_of_a_picture_show_as_much_more_as_the_whole_of_it() {
        let half = ScreenPart::from([0.0, 0.5, 1.0, 0.5]);
        let framing = Framing::new(half, 8.0 / 3.0);
        assert!((framing.aspect_ratio - 16.0 / 3.0).abs() < 1e-5);
        assert!(framing.spread.abs_diff_eq(Vec2::new(2.0, 1.0), 1e-6));
    }

    #[test]
    fn a_part_that_is_alone_shows_more_because_of_its_own_shape() {
        let half = ScreenPart::from([0.5, 0.0, 0.5, 1.0]);
        let spread = |aspect_ratio| Framing::alone(half, aspect_ratio).spread;
        assert!(spread(4.0 / 3.0).abs_diff_eq(Vec2::new(1.0, 2.0), 1e-6));
        assert!(spread(8.0 / 3.0).abs_diff_eq(Vec2::ONE, 1e-6));
    }
}
