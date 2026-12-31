use std::borrow::Cow;

use crate::DecodeError;
use crate::source::SourceFile;
use crate::texture::TextureImage;

/// Where the content of a picture is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PictureContent {
    /// In the file.
    Inside(Vec<u8>),
    /// Beside it, under the first of these names that exists.
    Beside(Vec<String>),
}

/// A picture as a file keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExchangePicture {
    /// Its name.
    pub(crate) name: String,
    /// What it shows.
    pub(crate) content: PictureContent,
}

impl ExchangePicture {
    /// The pixels, `file` being the one that has the picture.
    pub(super) fn decode(&self, file: &SourceFile<'_>) -> Result<TextureImage, DecodeError> {
        let content = match &self.content {
            PictureContent::Inside(content) => Cow::Borrowed(content.as_slice()),
            PictureContent::Beside(names) => Cow::Owned(file.neighbour(names)?),
        };
        TextureImage::decode_picture(&content, &self.name).map_err(|source| DecodeError::NamedPicture {
            name: self.name.clone(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_is_not_one_is_named() {
        let picture = ExchangePicture {
            name: "wood.png".to_owned(),
            content: PictureContent::Inside(vec![0; 8]),
        };
        let error = picture.decode(&SourceFile::alone(&[]));
        let error = error.expect_err("zeros are no picture");
        assert_eq!(error.to_string(), "the picture `wood.png` cannot be read");
    }
}
