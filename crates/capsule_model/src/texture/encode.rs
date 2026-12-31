use std::collections::HashMap;

use super::TextureImage;
use super::compressed_block::{BLOCK_EDGE, BLOCK_PIXELS, CompressedBlock, INDEX_BITS};
use super::decode::{
    FORMAT_COMPRESSED, FORMAT_I8, FORMAT_IA8, FORMAT_RGB5A3, FORMAT_RGB565, FORMAT_RGBA8, IMAGE_FORMAT,
    IMAGE_HEIGHT, IMAGE_WIDTH, PIXEL_SIZE,
};
use super::pixel::{Rgba, TRANSPARENT, exact_grey, exact_intensity, exact_rgb5a3, exact_rgb565};
use crate::hsd::ArchiveWriter;

const IMAGE_SIZE: usize = 0x18;
/// Gives the two bytes that are exactly a colour, if there are some.
type PackColour = fn(Rgba) -> Option<u16>;
/// Width and height of the tiles of the formats that have two or four bytes for a pixel.
const TILE_EDGES: (usize, usize) = (4, 4);
/// Width and height of the tiles of the formats that have a byte for a pixel.
const BYTE_TILE_EDGES: (usize, usize) = (8, 4);
/// How many blocks a tile of compressed blocks has across and down.
const BLOCKS_PER_TILE: usize = 2;

/// Writes an image as it is, in the smallest format that loses nothing of it, and tells where it is.
///
/// Nothing is written when the image is too large for the format.
pub(crate) fn encode(writer: &mut ArchiveWriter, image: &TextureImage) -> Option<usize> {
    let width = u16::try_from(image.width).ok()?;
    let height = u16::try_from(image.height).ok()?;
    let (format, texels) = texels(image);
    let texels = writer.blocks(&texels);
    let structure = writer.structure(IMAGE_SIZE);
    writer.point(structure, texels);
    writer.set(structure + IMAGE_WIDTH, width.to_be_bytes());
    writer.set(structure + IMAGE_HEIGHT, height.to_be_bytes());
    writer.set(structure + IMAGE_FORMAT, format.to_be_bytes());
    Some(structure)
}

/// The smallest format that loses nothing of an image, and the image in it.
fn texels(image: &TextureImage) -> (u32, Vec<u8>) {
    if let Some(texels) = compressed(image) {
        return (FORMAT_COMPRESSED, texels);
    }
    let bytes = tiles(image, BYTE_TILE_EDGES).flatten();
    if let Some(texels) = bytes.map(exact_intensity).collect() {
        return (FORMAT_I8, texels);
    }
    let packed = |pack: PackColour| -> Option<Vec<u8>> {
        let colours = tiles(image, TILE_EDGES).flatten().map(pack);
        let colours = colours.collect::<Option<Vec<u16>>>()?;
        Some(colours.into_iter().flat_map(u16::to_be_bytes).collect())
    };
    let formats: [(u32, PackColour); 3] = [
        (FORMAT_RGB565, exact_rgb565),
        (FORMAT_RGB5A3, exact_rgb5a3),
        (FORMAT_IA8, exact_grey),
    ];
    let mut formats = formats.into_iter();
    let small = formats.find_map(|(format, pack)| Some((format, packed(pack)?)));
    small.unwrap_or_else(|| {
        let whole = tiles(image, TILE_EDGES).flat_map(|tile| whole_colours(&tile));
        (FORMAT_RGBA8, whole.collect())
    })
}

/// The compressed blocks that show exactly an image, if there are some.
fn compressed(image: &TextureImage) -> Option<Vec<u8>> {
    let mut known: HashMap<Vec<Rgba>, Option<CompressedBlock>> = HashMap::new();
    let mut texels = Vec::new();
    let edge = BLOCK_EDGE * BLOCKS_PER_TILE;
    for tile in tiles(image, (edge, edge)) {
        for place in 0..BLOCKS_PER_TILE * BLOCKS_PER_TILE {
            let top = place / BLOCKS_PER_TILE * BLOCK_EDGE;
            let left = place % BLOCKS_PER_TILE * BLOCK_EDGE;
            let pixels: [Rgba; BLOCK_PIXELS] = std::array::from_fn(|pixel| {
                tile[(top + pixel / BLOCK_EDGE) * edge + left + pixel % BLOCK_EDGE]
            });
            let mut colours = pixels.to_vec();
            colours.sort_unstable();
            colours.dedup();
            let block = *known
                .entry(colours)
                .or_insert_with_key(|colours| CompressedBlock::of(colours));
            let block = block?;
            texels.extend([block.first, block.second].into_iter().flat_map(u16::to_be_bytes));
            for row in pixels.as_chunks::<BLOCK_EDGE>().0 {
                let indices = row.iter().map(|colour| block.index(*colour).unwrap_or_default());
                texels.push(indices.fold(0, |row, index| row << INDEX_BITS | index as u8));
            }
        }
    }
    Some(texels)
}

/// The colours of an image tile after tile, those that are out of it being the ones of its sides.
fn tiles(image: &TextureImage, (tile_width, tile_height): (usize, usize)) -> impl Iterator<Item = Vec<Rgba>> {
    let (width, height) = (image.width as usize, image.height as usize);
    let rows: Vec<_> = image
        .pixels
        .as_chunks::<PIXEL_SIZE>()
        .0
        .chunks(width.max(1))
        .collect();
    let corners = (0..height)
        .step_by(tile_height)
        .flat_map(move |top| (0..width).step_by(tile_width).map(move |left| (left, top)));
    corners.map(move |(left, top)| {
        let colours = (0..tile_width * tile_height).map(|place| {
            let row = rows.get(top + place / tile_width).or_else(|| rows.last());
            let colour = row.and_then(|row| row.get(left + place % tile_width).or_else(|| row.last()));
            colour.copied().unwrap_or(TRANSPARENT)
        });
        colours.collect()
    })
}

/// A tile whose opacities and reds come before its greens and blues.
fn whole_colours(tile: &[Rgba]) -> Vec<u8> {
    let first = tile.iter().flat_map(|[red, _, _, alpha]| [*alpha, *red]);
    first
        .chain(tile.iter().flat_map(|[_, green, blue, _]| [*green, *blue]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::Archive;
    use crate::texture::decode;

    fn read_again(image: &TextureImage) -> (u32, TextureImage) {
        let mut writer = ArchiveWriter::default();
        let structure = encode(&mut writer, image).expect("a small image");
        let file = writer.finish(&[]).expect("a small file");
        let archive = Archive::parse(&file).expect("a valid file");
        let format = archive.data().u32(structure + IMAGE_FORMAT).expect("a format");
        (format, decode(&archive, structure, None).expect("a valid image"))
    }

    #[test]
    fn an_image_loses_nothing() {
        let image = |colours: [Rgba; 2]| {
            // Neither its width nor its height ends with a tile.
            let pixels = (0..5 * 6).flat_map(|place| colours[usize::from(place % 7 == 0)]);
            TextureImage::new(5, 6, pixels.collect())
        };
        for (colours, format) in [
            ([[255, 0, 0, 255], [0, 255, 255, 255]], FORMAT_COMPRESSED),
            ([[255, 0, 0, 255], [255, 0, 0, 0]], FORMAT_COMPRESSED),
            ([[255, 0, 0, 255], TRANSPARENT], FORMAT_RGB5A3),
            ([[7, 7, 7, 7], [9, 9, 9, 9]], FORMAT_I8),
            ([[255, 0, 0, 255], [0, 255, 17, 0]], FORMAT_RGB5A3),
            ([[7, 7, 7, 255], [9, 9, 9, 3]], FORMAT_IA8),
            ([[255, 0, 0, 255], [1, 2, 3, 4]], FORMAT_RGBA8),
        ] {
            let image = image(colours);
            assert_eq!(read_again(&image), (format, image));
        }
    }

    #[test]
    fn an_image_with_many_colours_in_a_block_is_not_compressed() {
        let pixels = (0..64_u8).flat_map(|place| [(place * 4) | (place >> 4), 0, 0, 255]);
        let red = |value: u8| ((value >> 3) << 3) | (value >> 5);
        let pixels: Vec<u8> = pixels
            .map(|value| if value == 255 { value } else { red(value) })
            .collect();
        let image = TextureImage::new(8, 8, pixels);
        assert_eq!(read_again(&image), (FORMAT_RGB565, image));
    }

    #[test]
    fn an_image_that_is_too_large_is_not_written() {
        let image = TextureImage::new(1 << 16, 0, Vec::new());
        assert_eq!(encode(&mut ArchiveWriter::default(), &image), None);
    }
}
