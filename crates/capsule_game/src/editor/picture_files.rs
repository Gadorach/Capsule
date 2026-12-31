use std::fs;
use std::path::{Path, PathBuf};

use capsule_content::asset::AssetReference;
use capsule_model::source::{Decode as _, SourceFile};
use capsule_model::texture::TextureImage;
use image::ExtendedColorType;

use super::EditorError;
use crate::screen::PictureName;

/// Format of the copies.
const COPY_EXTENSION: &str = "png";
/// What stands for the characters that no identifier has.
const FILLER: char = '_';

/// A text as an identifier, or as a part of one.
pub fn identifier(text: &str) -> String {
    let letters = text.to_lowercase();
    let letters = letters.chars().map(|letter| {
        let is_allowed = letter.is_ascii_lowercase() || letter.is_ascii_digit();
        if is_allowed { letter } else { FILLER }
    });
    letters.collect()
}

/// The identifier of a file, or of a file in a container.
pub fn file_identifier(file: &AssetReference) -> String {
    let name = identifier(file.file.as_str());
    match file.entry {
        Some(entry) => format!("{name}{FILLER}{entry}"),
        None => name,
    }
}

/// The name of the copy of a picture, without its extension, which is also the one of the picture that comes back.
pub fn copy_stem(name: &PictureName) -> String {
    format!("{}{FILLER}{}", file_identifier(&name.file), name.position)
}

/// The name of the copy of a picture.
pub fn copy_name(name: &PictureName) -> String {
    format!("{}.{COPY_EXTENSION}", copy_stem(name))
}

/// Reads a picture of the player, whose sides cannot be longer than some number of pixels.
pub fn read_picture(path: &Path, longest_side: usize) -> Result<TextureImage, EditorError> {
    let content = fs::read(path).map_err(|source| EditorError::Copy {
        path: path.to_owned(),
        source,
    })?;
    let picture = TextureImage::decode(&SourceFile::alone(&content));
    let picture = picture.map_err(|source| EditorError::Picture {
        path: path.to_owned(),
        source: Box::new(source),
    })?;
    let longest = picture.width.max(picture.height) as usize;
    if longest > longest_side {
        return Err(EditorError::LongSide {
            path: path.to_owned(),
            longest,
            longest_side,
        });
    }
    Ok(picture)
}

/// Writes the copy of a picture.
pub fn write_picture(path: &Path, picture: &TextureImage) -> Result<(), EditorError> {
    let TextureImage {
        width,
        height,
        pixels,
        ..
    } = picture;
    image::save_buffer(path, pixels, *width, *height, ExtendedColorType::Rgba8).map_err(|source| {
        EditorError::Export {
            path: path.to_owned(),
            source,
        }
    })
}

/// The files of a folder, by their names without extension.
pub fn files_of(folder: &Path) -> Result<Vec<(String, PathBuf)>, EditorError> {
    let unreadable = |source| EditorError::Copy {
        path: folder.to_owned(),
        source,
    };
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
            files.push((stem.to_lowercase(), path));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_named_after_its_file_and_its_position() {
        let file = AssetReference::inside("DP000a.pzz".to_owned().try_into().expect("a name"), 4);
        assert_eq!(
            copy_name(&PictureName { file, position: 12 }),
            "dp000a_pzz_4_12.png"
        );
        assert_eq!(identifier("Mes écrans 2"), "mes__crans_2");
    }
}
