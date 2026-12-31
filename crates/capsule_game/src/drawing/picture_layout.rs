use glam::{UVec2, Vec2};

/// Percentage of the pixels of the window at which the game is as sharp as the window.
pub const FULL_RESOLUTION: u32 = 100;

/// How the game is drawn in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureOptions {
    /// Width and height of its shape.
    pub shape: [u32; 2],
    /// Pixels drawn along a line of those it covers, as a percentage.
    pub resolution: u32,
    /// The part of the window that it can take.
    pub area: PictureArea,
}

/// A part of a window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureArea {
    /// Upper left corner.
    pub corner: [u32; 2],
    /// Width and height.
    pub size: [u32; 2],
}

impl PictureArea {
    /// The whole of a window.
    #[must_use]
    pub const fn whole(window: [u32; 2]) -> Self {
        Self {
            corner: [0, 0],
            size: window,
        }
    }

    /// What is left of a window under some of its lines.
    #[must_use]
    pub fn under(window: [u32; 2], lines: u32) -> Self {
        let [width, height] = window;
        let top = lines.min(height.saturating_sub(1));
        Self {
            corner: [0, top],
            size: [width, height - top],
        }
    }
}

/// Where the picture of the game is in a window, and how many pixels are drawn for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureLayout {
    /// Upper left corner in the window, in pixels.
    pub corner: [u32; 2],
    /// Width and height in the window, in pixels.
    pub size: [u32; 2],
    /// Width and height of what is drawn, in pixels.
    pub drawn: [u32; 2],
}

impl PictureLayout {
    /// Puts the largest picture of the shape in the middle of its part of the window.
    #[must_use]
    pub fn new(options: PictureOptions) -> Self {
        let PictureArea {
            corner: [left, top],
            size: [width, height],
        } = options.area;
        let [across, down] = options.shape;
        let size = [
            scaled(height, across, down).min(width).max(1),
            scaled(width, down, across).min(height).max(1),
        ];
        Self {
            corner: [
                left + width.saturating_sub(size[0]) / 2,
                top + height.saturating_sub(size[1]) / 2,
            ],
            size,
            drawn: size.map(|length| scaled(length, options.resolution, FULL_RESOLUTION).max(1)),
        }
    }

    /// Where a pixel of the window is on the picture, from -1 to 1 to the right and upwards, unless it is beside it.
    #[must_use]
    pub fn share(&self, pixel: Vec2) -> Option<Vec2> {
        let [corner, size] = [self.corner, self.size].map(|pair| UVec2::from(pair).as_vec2());
        let share = (pixel - corner) / size * 2.0 - Vec2::ONE;
        (share.abs().max_element() <= 1.0).then_some(share * Vec2::new(1.0, -1.0))
    }

    /// Whether the game is drawn on the window itself.
    #[must_use]
    pub fn covers(&self, window: [u32; 2]) -> bool {
        self.corner == [0, 0] && self.size == window && self.drawn == window
    }
}

/// A length multiplied by a fraction, to the nearest pixel.
fn scaled(length: u32, numerator: u32, denominator: u32) -> u32 {
    let doubled = u64::from(length) * u64::from(numerator) * 2 + u64::from(denominator);
    u32::try_from(doubled / (u64::from(denominator) * 2)).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: [u32; 2] = [4, 3];
    const WIDE: [u32; 2] = [16, 9];

    fn layout(window: [u32; 2], shape: [u32; 2], resolution: u32) -> PictureLayout {
        let options = PictureOptions {
            shape,
            resolution,
            area: PictureArea::whole(window),
        };
        PictureLayout::new(options)
    }

    #[test]
    fn a_pixel_has_its_place_on_the_picture() {
        let layout = layout([1000, 600], ORIGINAL, FULL_RESOLUTION);
        let share = |x, y| layout.share(Vec2::new(x, y)).map(|share| share.to_array());
        assert_eq!(share(500.0, 300.0), Some([0.0, 0.0]));
        assert_eq!(share(900.0, 0.0), Some([1.0, 1.0]));
        assert_eq!(share(100.0, 450.0), Some([-1.0, -0.5]));
        assert_eq!(share(99.0, 300.0), None);
    }

    #[test]
    fn a_picture_leaves_the_top_of_the_window() {
        let options = PictureOptions {
            shape: WIDE,
            resolution: FULL_RESOLUTION,
            area: PictureArea::under([1600, 940], 40),
        };
        let layout = PictureLayout::new(options);
        assert_eq!((layout.corner, layout.size), ([0, 40], [1600, 900]));
        let under = |window| {
            let area = PictureArea::under(window, 40);
            PictureLayout::new(PictureOptions { area, ..options })
        };
        let lower = under([1600, 440]);
        assert_eq!((lower.corner, lower.size), ([444, 40], [711, 400]));
        assert_eq!(under([1, 1]).size, [1, 1]);
    }

    #[test]
    fn a_picture_stays_in_its_part_of_the_window() {
        let layout = PictureLayout::new(PictureOptions {
            shape: WIDE,
            resolution: FULL_RESOLUTION,
            area: PictureArea {
                corner: [900, 100],
                size: [320, 400],
            },
        });
        assert_eq!((layout.corner, layout.size), ([900, 210], [320, 180]));
        assert!(!layout.covers([320, 180]));
    }

    #[test]
    fn a_picture_of_the_shape_of_the_window_covers_it() {
        let window = [1920, 1080];
        let wide = layout(window, WIDE, FULL_RESOLUTION);
        assert!(wide.covers(window));
        assert_eq!(wide.corner, [0, 0]);
    }

    #[test]
    fn a_picture_of_another_shape_is_in_the_middle() {
        let original = layout([1920, 1080], ORIGINAL, FULL_RESOLUTION);
        assert_eq!((original.corner, original.size), ([240, 0], [1440, 1080]));
        assert!(!original.covers([1920, 1080]));
        let wide = layout([800, 1000], WIDE, FULL_RESOLUTION);
        assert_eq!((wide.corner, wide.size), ([0, 275], [800, 450]));
        let widest = layout([1920, 1080], [21, 9], FULL_RESOLUTION);
        assert_eq!((widest.corner, widest.size), ([0, 128], [1920, 823]));
    }

    #[test]
    fn the_resolution_only_changes_what_is_drawn() {
        let half = layout([1920, 1080], WIDE, 50);
        assert_eq!((half.size, half.drawn), ([1920, 1080], [960, 540]));
        let twice = layout([640, 480], ORIGINAL, 200);
        assert_eq!((twice.size, twice.drawn), ([640, 480], [1280, 960]));
    }

    #[test]
    fn a_window_without_any_size_still_has_a_picture() {
        let tiny = layout([1, 1], ORIGINAL, 10);
        assert_eq!((tiny.size, tiny.drawn), ([1, 1], [1, 1]));
    }
}
