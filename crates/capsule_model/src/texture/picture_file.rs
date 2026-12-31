use capsule_disc::bytes::ByteView;

use super::TextureImage;
use super::decode::decode_stored;
use super::palette::read_palette;
use super::stored_image::StoredImage;
use crate::DecodeError;

const SIGNATURE: u32 = 0x0020_af30;
const COUNT: usize = 0x04;
const TABLE: usize = 0x08;
const ROW_SIZE: usize = 0x08;
const ROW_PALETTE: usize = 0x04;

const IMAGE_HEIGHT: usize = 0x00;
const IMAGE_WIDTH: usize = 0x02;
const IMAGE_FORMAT: usize = 0x04;
const IMAGE_TEXELS: usize = 0x08;

const PALETTE_COUNT: usize = 0x00;
const PALETTE_FORMAT: usize = 0x04;
const PALETTE_COLOURS: usize = 0x08;

/// The pictures of a file that holds nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PictureFile {
    /// The pictures, in the order of the file.
    pub pictures: Vec<TextureImage>,
}

impl PictureFile {
    /// Whether a file holds pictures and nothing else.
    #[must_use]
    pub fn recognises(file: &[u8]) -> bool {
        file.starts_with(&SIGNATURE.to_be_bytes())
    }

    /// Decodes a file of pictures.
    ///
    /// # Errors
    /// Fails when the file is of another kind, or refers to data outside itself.
    pub fn decode(file: &[u8]) -> Result<Self, DecodeError> {
        let data = ByteView::new(file);
        if !Self::recognises(file) {
            return Err(DecodeError::NotAPictureFile);
        }
        let table = position(data, TABLE)?;
        let pictures = (0..position(data, COUNT)?)
            .map(|index| read_picture(data, table + index * ROW_SIZE))
            .collect::<Result<_, _>>()?;
        Ok(Self { pictures })
    }
}

fn read_picture(data: ByteView, row: usize) -> Result<TextureImage, DecodeError> {
    let image = position(data, row)?;
    let stored = StoredImage {
        width: data.u16(image + IMAGE_WIDTH)?.into(),
        height: data.u16(image + IMAGE_HEIGHT)?.into(),
        format: data.u32(image + IMAGE_FORMAT)?,
        texels: position(data, image + IMAGE_TEXELS)?,
    };
    let colours = match position(data, row + ROW_PALETTE)? {
        0 => Vec::new(),
        palette => read_palette(
            data,
            position(data, palette + PALETTE_COLOURS)?,
            data.u16(palette + PALETTE_COUNT)?.into(),
            data.u32(palette + PALETTE_FORMAT)?,
        )?,
    };
    decode_stored(data, &stored, &colours)
}

fn position(data: ByteView, offset: usize) -> Result<usize, DecodeError> {
    Ok(data.u32(offset)? as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_found_through_its_row() {
        let words: [u32; 10] = [SIGNATURE, 1, 0x0c, 0x14, 0, 0x0004_0008, 1, 0x20, 0x4141_4141, 0];
        let mut file: Vec<u8> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
        file.resize(0x40, 0x41);
        let pictures = PictureFile::decode(&file).expect("a valid file").pictures;
        assert_eq!((pictures[0].width, pictures[0].height), (8, 4));
        assert_eq!(pictures[0].pixels[..4], [0x41; 4]);
    }

    #[test]
    fn another_file_is_refused() {
        assert!(matches!(
            PictureFile::decode(&[0; 16]),
            Err(DecodeError::NotAPictureFile)
        ));
    }
}
