use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder, ImageFormat, ImageResult};

use super::TextureImage;
use super::pixel::Rgba;
use crate::DecodeError;
use crate::source::{Decode, SourceFile};

/// Formats of the pictures that stand alone in a file.
const FORMATS: [ImageFormat; 4] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::Bmp,
    ImageFormat::WebP,
];

impl Decode for TextureImage {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        Self::decode_picture(file.content, "").map_err(DecodeError::Picture)
    }
}

impl TextureImage {
    /// Whether a file is a picture any program can show.
    pub(crate) fn recognises(content: &[u8]) -> bool {
        image::guess_format(content).is_ok_and(|format| FORMATS.contains(&format))
    }

    /// Decodes a picture, whose name tells the format when its content does not.
    pub(crate) fn decode_picture(content: &[u8], name: &str) -> ImageResult<Self> {
        let format = image::guess_format(content).or_else(|_| ImageFormat::from_path(name))?;
        let picture = image::load_from_memory_with_format(content, format)?.into_rgba8();
        let (width, height) = picture.dimensions();
        Ok(Self::new(width, height, picture.into_raw()))
    }

    /// The picture as a PNG file, which any program can show.
    ///
    /// # Errors
    /// Fails when it is too large for the format.
    pub fn to_png(&self) -> ImageResult<Vec<u8>> {
        let mut content = Vec::new();
        let colours = ExtendedColorType::Rgba8;
        PngEncoder::new(&mut content).write_image(&self.pixels, self.width, self.height, colours)?;
        Ok(content)
    }

    /// Whether something is seen through a part of the picture.
    pub(crate) fn has_holes(&self) -> bool {
        let (pixels, _): (&[Rgba], _) = self.pixels.as_chunks();
        pixels.iter().any(|&[.., alpha]| alpha < u8::MAX)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{DynamicImage, GrayImage};

    use super::*;

    fn grey(format: ImageFormat) -> Vec<u8> {
        let grey = GrayImage::from_raw(2, 1, vec![0, 200]).expect("two pixels");
        let mut content = Cursor::new(Vec::new());
        let written = DynamicImage::ImageLuma8(grey).write_to(&mut content, format);
        written.expect("a picture");
        content.into_inner()
    }

    #[test]
    fn every_format_gives_the_same_pixels() {
        for (format, name) in [
            (ImageFormat::Png, "grey"),
            (ImageFormat::Bmp, "grey"),
            (ImageFormat::Tga, "grey.tga"),
        ] {
            let found = TextureImage::decode_picture(&grey(format), name).expect("a picture");
            assert_eq!((found.width, found.height), (2, 1));
            assert_eq!(found.pixels, [0, 0, 0, 255, 200, 200, 200, 255]);
        }
    }

    #[test]
    fn a_picture_that_is_written_is_the_same() {
        let picture = TextureImage::new(1, 2, vec![1, 2, 3, 4, 250, 251, 252, 253]);
        let content = picture.to_png().expect("a picture");
        assert_eq!(
            TextureImage::decode_picture(&content, "").expect("a picture"),
            picture
        );
    }

    #[test]
    fn a_picture_is_known_by_its_first_bytes() {
        assert!(TextureImage::recognises(&grey(ImageFormat::Png)));
        assert!(TextureImage::recognises(&grey(ImageFormat::Jpeg)));
        assert!(!TextureImage::recognises(&[0, 0, 1, 0, 0, 0, 0, 0]));
    }
}
