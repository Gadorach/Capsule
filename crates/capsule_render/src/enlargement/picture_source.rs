use capsule_model::texture::{TextureImage, TextureWrap, spread_colours};

use super::{PictureTile, PictureUse};

/// Numbers of a pixel the network reads, the last one always being nothing.
pub(super) type NetworkPixel = [f32; 4];

const ALPHA: usize = 3;
/// Least alpha of a pixel whose colour is seen.
const LEAST_ALPHA: u8 = 8;
/// What the network reads of a picture.
#[derive(Debug)]
pub(super) struct PictureSource {
    size: [usize; 2],
    wrap: [TextureWrap; 2],
    /// Its colours, those that its holes hide being taken from around them.
    pub(super) colours: Vec<NetworkPixel>,
    /// Its alpha as shades of grey, or nothing when all of it is opaque.
    pub(super) alphas: Option<Vec<NetworkPixel>>,
}

impl PictureSource {
    /// Reads a picture, whose holes the network looks at from `reach` pixels at most.
    ///
    /// There is nothing to read when it has the same colour everywhere.
    pub(super) fn new(image: &TextureImage, shown: PictureUse, reach: usize) -> Option<Self> {
        let (pixels, _): (&[[u8; 4]], _) = image.pixels.as_chunks();
        let first = pixels.first()?;
        if pixels.iter().all(|pixel| pixel == first) {
            return None;
        }
        let size = [image.width as usize, image.height as usize];
        let is_opaque = pixels.iter().all(|pixel| pixel[ALPHA] == u8::MAX);
        let colours: Vec<_> = pixels
            .iter()
            .map(|&[red, green, blue, _]| [red, green, blue].map(share))
            .collect();
        let colours = if is_opaque || !shown.has_holes {
            colours
        } else {
            let seen = pixels.iter().map(|pixel| pixel[ALPHA] >= LEAST_ALPHA).collect();
            spread_colours(colours, seen, size, reach)
        };
        Some(Self {
            size,
            wrap: shown.wrap,
            colours: colours.into_iter().map(read).collect(),
            alphas: (!is_opaque).then(|| {
                pixels
                    .iter()
                    .map(|pixel| read([share(pixel[ALPHA]); 3]))
                    .collect()
            }),
        })
    }

    /// The parts of the picture that are made larger one after the other.
    pub(super) fn tiles(&self) -> impl Iterator<Item = PictureTile> + use<> {
        PictureTile::all(self.size)
    }

    /// The pixels of a tile with those around it, `reach` on each side, as the surfaces show them.
    pub(super) fn tile(&self, pixels: &[NetworkPixel], tile: PictureTile, reach: usize) -> Vec<NetworkPixel> {
        let [columns, rows] = [0, 1].map(|axis| {
            let first = tile.corner[axis] as isize - reach as isize;
            let places = (first..).take(tile.size[axis] + 2 * reach);
            let places = places.map(|place| wrapped(place, self.size[axis], self.wrap[axis]));
            places.collect::<Vec<_>>()
        });
        let row = |row: &usize| {
            let start = row * self.size[0];
            columns.iter().map(move |column| pixels[start + column])
        };
        rows.iter().flat_map(row).collect()
    }
}

fn share(value: u8) -> f32 {
    f32::from(value) / f32::from(u8::MAX)
}

const fn read([red, green, blue]: [f32; 3]) -> NetworkPixel {
    [red, green, blue, 0.0]
}

/// Where a place beyond the edges of a picture is on it, along an axis.
fn wrapped(place: isize, length: usize, wrap: TextureWrap) -> usize {
    let length = length as isize;
    let place = match wrap {
        TextureWrap::Clamp => place.clamp(0, length - 1),
        TextureWrap::Repeat => place.rem_euclid(length),
        TextureWrap::Mirror => {
            let place = place.rem_euclid(2 * length);
            place.min(2 * length - 1 - place)
        }
    };
    place as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPEATED: PictureUse = PictureUse {
        wrap: [TextureWrap::Repeat, TextureWrap::Clamp],
        has_holes: true,
    };

    fn reds(pixels: &[NetworkPixel]) -> Vec<f32> {
        pixels.iter().map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn what_is_around_a_tile_is_what_the_surfaces_show_there() {
        let picture = [[0, 0, 0, 255], [51, 0, 0, 255], [102, 0, 0, 255]].concat();
        let image = TextureImage::new(3, 1, picture);
        let source = PictureSource::new(&image, REPEATED, 1).expect("a picture");
        assert_eq!(source.alphas, None);
        let tile = source.tiles().next().expect("a tile");
        let row = [0.4, 0.0, 0.2, 0.4, 0.0];
        assert_eq!(reds(&source.tile(&source.colours, tile, 1)), [row; 3].concat());
        let mirrored = [-2, -1, 0, 1, 2, 3, 4].map(|place| wrapped(place, 3, TextureWrap::Mirror));
        assert_eq!(mirrored, [1, 0, 0, 1, 2, 2, 1]);
    }

    #[test]
    fn the_colours_that_holes_hide_come_from_around_them() {
        let picture = [[255, 0, 0, 255], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]].concat();
        let image = TextureImage::new(4, 1, picture);
        let source = PictureSource::new(&image, REPEATED, 2).expect("a picture");
        assert_eq!(reds(&source.colours), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(source.alphas.as_deref().map(reds), Some(vec![1.0, 0.0, 0.0, 0.0]));
        let kept = PictureUse {
            has_holes: false,
            ..REPEATED
        };
        let source = PictureSource::new(&image, kept, 2).expect("a picture");
        assert_eq!(reds(&source.colours), [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_picture_of_one_colour_is_left_as_it_is() {
        let image = TextureImage::new(2, 1, [[7, 7, 7, 255]; 2].concat());
        assert!(PictureSource::new(&image, REPEATED, 1).is_none());
    }
}
