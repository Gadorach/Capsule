use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::compressed_block::{BLOCK_EDGE, BLOCK_INDICES, BLOCK_SIZE, CompressedBlock, INDEX_BITS};
use super::palette::read_palette;
use super::pixel::{Rgba, TRANSPARENT, grey, rgb5a3, rgb565};
use super::stored_image::StoredImage;
use super::{PackedChannel, TextureImage};
use crate::DecodeError;
use crate::hsd::Archive;

pub(super) const IMAGE_WIDTH: usize = 0x04;
pub(super) const IMAGE_HEIGHT: usize = 0x06;
pub(super) const IMAGE_FORMAT: usize = 0x08;
const PALETTE_FORMAT: usize = 0x04;
const PALETTE_COUNT: usize = 0x0c;

const FORMAT_I4: u32 = 0x0;
pub(super) const FORMAT_I8: u32 = 0x1;
const FORMAT_IA4: u32 = 0x2;
pub(super) const FORMAT_IA8: u32 = 0x3;
pub(super) const FORMAT_RGB565: u32 = 0x4;
pub(super) const FORMAT_RGB5A3: u32 = 0x5;
pub(super) const FORMAT_RGBA8: u32 = 0x6;
const FORMAT_CI4: u32 = 0x8;
const FORMAT_CI8: u32 = 0x9;
pub(super) const FORMAT_COMPRESSED: u32 = 0xe;

/// The two halves of a byte.
const HIGH_HALF: PackedChannel = PackedChannel {
    lowest_bit: 4,
    bits: 4,
};
const LOW_HALF: PackedChannel = PackedChannel {
    lowest_bit: 0,
    bits: 4,
};

/// Bytes of a tile.
const TILE_SIZE: usize = 32;
const HALF_BYTE_TILE: TileLayout = tile(8, 8, TILE_SIZE);
const BYTE_TILE: TileLayout = tile(8, 4, TILE_SIZE);
const TWO_BYTES_TILE: TileLayout = tile(4, 4, TILE_SIZE);
const FOUR_BYTES_TILE: TileLayout = tile(4, 4, TILE_SIZE * 2);

pub(super) const PIXEL_SIZE: usize = 4;
/// In `RGBA8` tiles, green and blue follow the alpha and red of the whole tile.
const RGBA8_HALF_TILE: usize = 32;

/// How one tile of a format is laid out.
#[derive(Clone, Copy)]
struct TileLayout {
    width: usize,
    height: usize,
    size: usize,
}

const fn tile(width: usize, height: usize, size: usize) -> TileLayout {
    TileLayout { width, height, size }
}

const fn tile_layout(format: u32) -> Option<TileLayout> {
    Some(match format {
        FORMAT_I4 | FORMAT_CI4 | FORMAT_COMPRESSED => HALF_BYTE_TILE,
        FORMAT_I8 | FORMAT_IA4 | FORMAT_CI8 => BYTE_TILE,
        FORMAT_IA8 | FORMAT_RGB565 | FORMAT_RGB5A3 => TWO_BYTES_TILE,
        FORMAT_RGBA8 => FOUR_BYTES_TILE,
        _ => return None,
    })
}

/// Decodes the texture described at `image`, with the palette described at `palette` if it needs one.
pub(crate) fn decode(
    archive: &Archive,
    image: usize,
    palette: Option<usize>,
) -> Result<TextureImage, DecodeError> {
    let data = archive.data();
    let stored = StoredImage {
        width: data.u16(image + IMAGE_WIDTH)?.into(),
        height: data.u16(image + IMAGE_HEIGHT)?.into(),
        format: data.u32(image + IMAGE_FORMAT)?,
        texels: archive.pointer(image).ok_or(DecodeError::MissingField {
            structure: "image",
            offset: image,
            field: "pixel data",
        })?,
    };
    let colours = match palette.and_then(|palette| Some((palette, archive.pointer(palette)?))) {
        Some((palette, colours)) => {
            let count = usize::from(data.u16(palette + PALETTE_COUNT)?);
            read_palette(data, colours, count, data.u32(palette + PALETTE_FORMAT)?)?
        }
        None => Vec::new(),
    };
    decode_stored(data, &stored, &colours)
}

/// The inputs to `decode` within a single read-only archive. Repeated
/// descriptors may refer to the same atlas. Indexed images can also
/// switch palettes while keeping the same texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ImageKey {
    texels: usize,
    dimensions: u32,
    format: u32,
    palette: Option<(usize, u32, u16)>,
}

impl ImageKey {
    pub(crate) fn read(archive: &Archive, image: usize, palette: Option<usize>) -> Option<Self> {
        let data = archive.data();
        let palette = match palette {
            Some(p) => Some((
                archive.pointer(p)?,
                data.u32(p + PALETTE_FORMAT).ok()?,
                data.u16(p + PALETTE_COUNT).ok()?,
            )),
            None => None,
        };
        Some(Self {
            texels: archive.pointer(image)?,
            dimensions: data.u32(image + IMAGE_WIDTH).ok()?,
            format: data.u32(image + IMAGE_FORMAT).ok()?,
            palette,
        })
    }

    pub(crate) fn is_compressed(self) -> bool {
        self.format == FORMAT_COMPRESSED && self.palette.is_none()
    }
}

/// Decodes the pixels of a texture, `palette` holding the colours an indexed one refers to.
pub(super) fn decode_stored(
    data: ByteView,
    image: &StoredImage,
    palette: &[Rgba],
) -> Result<TextureImage, DecodeError> {
    let &StoredImage {
        width,
        height,
        format,
        texels,
    } = image;
    let layout = tile_layout(format).ok_or(DecodeError::UnknownTextureFormat { format })?;
    let mut pixels = vec![0; width * height * PIXEL_SIZE];
    let columns = width.div_ceil(layout.width);
    let rows = height.div_ceil(layout.height);
    for tile_index in 0..columns * rows {
        let tile = ByteView::new(data.slice(texels + tile_index * layout.size, layout.size)?);
        let left = tile_index % columns * layout.width;
        let top = tile_index / columns * layout.height;
        if format == FORMAT_COMPRESSED && left + 8 <= width && top + 8 <= height {
            let start = (top * width + left) * PIXEL_SIZE;
            decode_compressed_tile(tile.data(), &mut pixels[start..], width * PIXEL_SIZE);
            continue;
        }
        for y in 0..layout.height.min(height - top) {
            for x in 0..layout.width.min(width - left) {
                let texel = read_texel(tile, format, y * layout.width + x, (x, y), palette)?;
                let start = ((top + y) * width + left + x) * PIXEL_SIZE;
                pixels[start..start + PIXEL_SIZE].copy_from_slice(&texel);
            }
        }
    }
    Ok(TextureImage::new(width as u32, height as u32, pixels))
}

/// Four 4×4 blocks per GameCube CMPR tile. Decode the two endpoints and
/// their mixes once per block. The scalar reader handles partial edge tiles.
fn decode_compressed_tile(tile: &[u8], pixels: &mut [u8], stride: usize) {
    for (i, block) in tile.as_chunks::<BLOCK_SIZE>().0.iter().enumerate() {
        let colours = CompressedBlock {
            first: u16::from_be_bytes([block[0], block[1]]),
            second: u16::from_be_bytes([block[2], block[3]]),
        };
        let palette = colours.palette();
        let base = (i / 2 * stride + i % 2 * PIXEL_SIZE) * BLOCK_EDGE;
        for (y, &indices) in block[BLOCK_INDICES..].iter().enumerate() {
            let start = base + y * stride;
            let row = &mut pixels[start..start + BLOCK_EDGE * PIXEL_SIZE];
            let indices = usize::from(indices);
            row[..4].copy_from_slice(&palette[indices >> 6]);
            row[4..8].copy_from_slice(&palette[(indices >> 4) & 3]);
            row[8..12].copy_from_slice(&palette[(indices >> 2) & 3]);
            row[12..].copy_from_slice(&palette[indices & 3]);
        }
    }
}

/// The number of a texel that has half of a byte.
fn half_byte(tile: ByteView, index: usize) -> Result<u8, OutOfBounds> {
    let pair = tile.u8(index / 2)?;
    let half = if index.is_multiple_of(2) {
        HIGH_HALF
    } else {
        LOW_HALF
    };
    Ok(half.number(pair.into()))
}

fn read_texel(
    tile: ByteView,
    format: u32,
    index: usize,
    position: (usize, usize),
    palette: &[Rgba],
) -> Result<Rgba, OutOfBounds> {
    let indexed = |index: u8| palette.get(usize::from(index)).copied().unwrap_or(TRANSPARENT);
    Ok(match format {
        FORMAT_I4 => {
            let intensity = LOW_HALF.read(half_byte(tile, index)?.into());
            grey(intensity, intensity)
        }
        FORMAT_I8 => {
            let intensity = tile.u8(index)?;
            grey(intensity, intensity)
        }
        FORMAT_IA4 => {
            let packed = tile.u8(index)?.into();
            grey(LOW_HALF.read(packed), HIGH_HALF.read(packed))
        }
        FORMAT_IA8 => {
            let [alpha, intensity] = tile.u16(index * 2)?.to_be_bytes();
            grey(intensity, alpha)
        }
        FORMAT_RGB565 => rgb565(tile.u16(index * 2)?),
        FORMAT_RGB5A3 => rgb5a3(tile.u16(index * 2)?),
        FORMAT_RGBA8 => {
            let [alpha, red] = tile.u16(index * 2)?.to_be_bytes();
            let [green, blue] = tile.u16(RGBA8_HALF_TILE + index * 2)?.to_be_bytes();
            [red, green, blue, alpha]
        }
        FORMAT_CI4 => indexed(half_byte(tile, index)?),
        FORMAT_CI8 => indexed(tile.u8(index)?),
        _ => read_compressed_texel(tile, position)?,
    })
}

/// Each tile holds four blocks of 4 by 4 pixels, sharing two colours and two mixes of them.
fn read_compressed_texel(tile: ByteView, (x, y): (usize, usize)) -> Result<Rgba, OutOfBounds> {
    let block_index = y / BLOCK_EDGE * 2 + x / BLOCK_EDGE;
    let block = ByteView::new(tile.slice(block_index * BLOCK_SIZE, BLOCK_SIZE)?);
    let row = block.u8(BLOCK_INDICES + y % BLOCK_EDGE)?;
    let shift = INDEX_BITS * (BLOCK_EDGE - 1 - x % BLOCK_EDGE);
    let index = usize::from(row >> shift) % (1 << INDEX_BITS);
    let block = CompressedBlock {
        first: block.u16(0)?,
        second: block.u16(2)?,
    };
    Ok(block.colour(index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::Archive;

    const IMAGE_SIZE: usize = 0x20;

    fn image(width: u16, height: u16, format: u32, texels: &[u8]) -> Vec<u8> {
        let mut data = vec![0; IMAGE_SIZE];
        data[..4].copy_from_slice(&(IMAGE_SIZE as u32).to_be_bytes());
        data[IMAGE_WIDTH..][..2].copy_from_slice(&width.to_be_bytes());
        data[IMAGE_HEIGHT..][..2].copy_from_slice(&height.to_be_bytes());
        data[IMAGE_FORMAT..][..4].copy_from_slice(&format.to_be_bytes());
        data.extend(texels);
        crate::hsd::tests_support::build(&data, &[0], &[])
    }

    fn decode_file(file: &[u8]) -> Result<TextureImage, DecodeError> {
        decode(&Archive::parse(file).expect("valid archive"), 0, None)
    }

    #[test]
    fn tiles_are_put_back_in_rows() {
        let mut texels = vec![0; 64];
        texels[0] = 0x11;
        texels[32] = 0x22;
        let texture = decode_file(&image(16, 4, FORMAT_I8, &texels)).expect("valid texture");
        assert_eq!(texture.pixels[..4], [0x11; 4]);
        assert_eq!(texture.pixels[8 * 4..][..4], [0x22; 4]);
    }

    #[test]
    fn compressed_tiles_match_individual_texels_including_transparency_and_edges() {
        let mut seed = 42u32;
        let data: Vec<_> = (0..9 * TILE_SIZE)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as u8
            })
            .collect();
        for (width, height) in [(8, 8), (16, 24), (19, 17), (3, 8)] {
            let image = StoredImage {
                width,
                height,
                format: FORMAT_COMPRESSED,
                texels: 0,
            };
            let pixels = decode_stored(ByteView::new(&data), &image, &[]).unwrap().pixels;
            for (i, actual) in pixels.chunks_exact(PIXEL_SIZE).enumerate() {
                let (x, y) = (i % width, i / width);
                let tile = (y / 8 * width.div_ceil(8) + x / 8) * TILE_SIZE;
                let expected = read_compressed_texel(ByteView::new(&data[tile..]), (x % 8, y % 8)).unwrap();
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn compressed_blocks_mix_their_two_colours() {
        let mut texels = vec![0; 32];
        texels[..5].copy_from_slice(&[0xf8, 0x00, 0x00, 0x00, 0b00_01_10_11]);
        let texture = decode_file(&image(8, 8, FORMAT_COMPRESSED, &texels)).expect("valid texture");
        let row: Vec<_> = texture.pixels[..16]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[0])
            .collect();
        assert_eq!(row, [255, 0, 159, 95]);
    }

    #[test]
    fn an_unknown_format_is_an_error() {
        let result = decode_file(&image(4, 4, 0x7, &[0; 32]));
        assert!(matches!(
            result,
            Err(DecodeError::UnknownTextureFormat { format: 7 })
        ));
    }
}
