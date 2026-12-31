use std::io::{self, Read};

use capsule_disc::image::DiscImage;

use crate::folder::ContentFile;

/// Reads an asset part after part, for those that are too long to be kept in memory.
///
/// Each reading goes to the disc, so that small ones deserve a buffer.
#[derive(Debug)]
pub struct AssetReader<'a>(Origin<'a>);

#[derive(Debug)]
enum Origin<'a> {
    /// The file of a mod.
    File(ContentFile),
    /// A file of the disc.
    Disc {
        image: &'a DiscImage,
        /// What is left to read.
        offset: u64,
        size: u64,
    },
}

impl<'a> AssetReader<'a> {
    pub(super) const fn of_file(file: ContentFile) -> Self {
        Self(Origin::File(file))
    }

    pub(super) const fn of_disc(image: &'a DiscImage, offset: u64, size: u64) -> Self {
        Self(Origin::Disc { image, offset, size })
    }
}

impl Read for AssetReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match &mut self.0 {
            Origin::File(file) => file.read(buffer),
            Origin::Disc { image, offset, size } => {
                let length = (buffer.len() as u64).min(*size);
                if length == 0 {
                    return Ok(0);
                }
                let part = image.read(*offset, length).map_err(io::Error::other)?;
                buffer[..part.len()].copy_from_slice(&part);
                *offset += length;
                *size -= length;
                Ok(part.len())
            }
        }
    }
}
