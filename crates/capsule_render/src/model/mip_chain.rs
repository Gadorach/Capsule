use std::iter;

use capsule_model::texture::TextureImage;

const BYTES_PER_PIXEL: usize = 4;
const ALPHA: usize = 3;
/// Pixels of a level covered by a pixel of the next one, on each axis.
const REDUCTION: u32 = 2;

/// The versions of an image that are smaller, each half the size of the one before, until one pixel is left.
pub(super) fn smaller_versions(image: &TextureImage) -> Vec<TextureImage> {
    let next = |version: &TextureImage| (version.width > 1 || version.height > 1).then(|| reduced(version));
    iter::successors(next(image), next).collect()
}

fn reduced(image: &TextureImage) -> TextureImage {
    let width = (image.width / REDUCTION).max(1);
    let height = (image.height / REDUCTION).max(1);
    let mut pixels = Vec::with_capacity(width as usize * height as usize * BYTES_PER_PIXEL);
    for y in 0..height {
        for x in 0..width {
            pixels.extend(average(image, x * REDUCTION, y * REDUCTION));
        }
    }
    TextureImage::new(width, height, pixels)
}

/// The average of a square of pixels, transparent ones not changing the colour.
fn average(image: &TextureImage, left: u32, top: u32) -> [u8; BYTES_PER_PIXEL] {
    let mut colour = [0u32; ALPHA];
    let mut plain_colour = [0u32; ALPHA];
    let mut alpha = 0;
    for y in top..top + REDUCTION {
        for x in left..left + REDUCTION {
            let (x, y) = (x.min(image.width - 1), y.min(image.height - 1));
            let start = (y as usize * image.width as usize + x as usize) * BYTES_PER_PIXEL;
            let opacity = u32::from(image.pixels[start + ALPHA]);
            for channel in 0..ALPHA {
                let value = u32::from(image.pixels[start + channel]);
                colour[channel] += value * opacity;
                plain_colour[channel] += value;
            }
            alpha += opacity;
        }
    }
    let count = REDUCTION * REDUCTION;
    let mut pixel = [0; BYTES_PER_PIXEL];
    for channel in 0..ALPHA {
        let value = colour[channel]
            .checked_div(alpha)
            .unwrap_or(plain_colour[channel] / count);
        pixel[channel] = value as u8;
    }
    pixel[ALPHA] = (alpha / count) as u8;
    pixel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_version_is_one_pixel() {
        let image = TextureImage::new(8, 2, vec![200; 8 * 2 * BYTES_PER_PIXEL]);
        let versions = smaller_versions(&image);
        let sizes: Vec<_> = versions
            .iter()
            .map(|version| [version.width, version.height])
            .collect();
        assert_eq!(sizes, [[4, 1], [2, 1], [1, 1]]);
        let mut values = versions.iter().flat_map(|version| &version.pixels);
        assert!(values.all(|&value| value == 200));
        assert!(smaller_versions(&versions[2]).is_empty());
    }

    #[test]
    fn transparent_pixels_do_not_change_the_colour() {
        let image = TextureImage::new(2, 1, vec![100, 100, 100, 255, 0, 0, 0, 0]);
        assert_eq!(smaller_versions(&image)[0].pixels, [100, 100, 100, 127]);
    }
}
