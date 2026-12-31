use std::fmt;

use super::colour::Tint;
use crate::video::{FilmFrame, Plane};

const CHANNELS: usize = 4;
/// Pixels that share a tint on each axis.
const TINT_SIZE: usize = 2;

/// Number of pictures in some seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureRate {
    /// The pictures.
    pub pictures: u32,
    /// The seconds.
    pub seconds: u32,
}

impl PictureRate {
    /// Number of the picture shown after some ticks, `tick_rate` being the ticks of a second.
    #[must_use]
    pub fn picture_at(self, ticks: u64, tick_rate: u32) -> u64 {
        let ticks_per_pictures = u64::from(self.seconds) * u64::from(tick_rate);
        (ticks * u64::from(self.pictures))
            .checked_div(ticks_per_pictures)
            .unwrap_or_default()
    }
}

/// A picture of a film.
#[derive(Clone, PartialEq, Eq)]
pub struct FilmPicture {
    /// Width and height, in pixels.
    pub size: [u32; 2],
    /// Red, green, blue and opacity of each pixel, from the upper left corner.
    pub pixels: Vec<u8>,
}

impl fmt::Debug for FilmPicture {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FilmPicture")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl From<&FilmFrame> for FilmPicture {
    fn from(frame: &FilmFrame) -> Self {
        let [width, height] = frame.size;
        let mut pixels = Vec::with_capacity(width * height * CHANNELS);
        let rows = frame.brightness.values.chunks(frame.brightness.width.max(1));
        for (position, row) in rows.take(height).enumerate() {
            let [blue, red] = [&frame.blue, &frame.red].map(|plane| row_of(plane, position / TINT_SIZE));
            let tints = blue.iter().zip(red).map(|(blue, red)| Tint::new(*blue, *red));
            let row = row.get(..width).unwrap_or(row);
            for (pair, tint) in row.chunks(TINT_SIZE).zip(tints) {
                pixels.extend(pair.iter().flat_map(|brightness| tint.pixel(*brightness)));
            }
        }
        Self {
            size: frame.size.map(|length| length as u32),
            pixels,
        }
    }
}

fn row_of(plane: &Plane, position: usize) -> &[u8] {
    let mut rows = plane.values.chunks(plane.width.max(1));
    rows.nth(position).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_pixels_share_a_tint() {
        let plane = |width, values: &[u8]| Plane {
            width,
            height: values.len() / width,
            values: values.to_vec(),
        };
        let frame = FilmFrame {
            size: [3, 2],
            brightness: plane(4, &[16, 235, 16, 9, 235, 16, 235, 9]),
            blue: plane(2, &[128; 2]),
            red: plane(2, &[128; 2]),
        };
        let picture = FilmPicture::from(&frame);
        assert_eq!((picture.size, picture.pixels.len()), ([3, 2], 24));
        let reds: Vec<u8> = picture.pixels.iter().step_by(CHANNELS).copied().collect();
        assert_eq!(reds, [0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn a_film_has_its_own_rate() {
        let rate = PictureRate {
            pictures: 30_000,
            seconds: 1001,
        };
        let shown = [0, 1, 2, 3, 60, 6006].map(|tick| rate.picture_at(tick, 60));
        assert_eq!(shown, [0, 0, 0, 1, 29, 3000]);
    }
}
