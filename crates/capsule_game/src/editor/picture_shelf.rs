use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_content::library::{ContentLibrary, ModelError};
use capsule_model::scene::SceneFile;
use capsule_model::texture::TextureImage;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::thumbnail;
use image::{ImageBuffer, Rgba};
use tracing::warn;

use super::EditDraft;
use crate::screen::{PictureName, PieceName};

/// Longest side of the small copies of the pictures, in pixels.
const THUMBNAIL_SIDE: u32 = 192;
/// Name of the small copies for the graphics card.
const THUMBNAIL: &str = "picture of the disc";

/// The pictures of the files the player works on.
#[derive(Debug)]
pub struct PictureShelf {
    library: Arc<ContentLibrary>,
    /// The files that have been read, or nothing for those that cannot be.
    files: BTreeMap<AssetReference, Option<ShelvedFile>>,
    thumbnails: BTreeMap<PictureName, Thumbnail>,
}

/// A file, and its pictures.
#[derive(Debug)]
struct ShelvedFile {
    scene: SceneFile,
    pictures: Vec<ShelvedPicture>,
}

/// A picture of a file.
#[derive(Debug, Clone)]
pub struct ShelvedPicture {
    /// The one of the disc.
    pub original: Arc<TextureImage>,
    /// The one that is shown, which is the same unless something takes its place.
    pub shown: Arc<TextureImage>,
}

impl ShelvedPicture {
    /// Whether another picture is shown.
    pub fn is_replaced(&self) -> bool {
        !Arc::ptr_eq(&self.original, &self.shown)
    }
}

/// The small copy of a picture.
struct Thumbnail {
    picture: Arc<TextureImage>,
    texture: TextureHandle,
}

impl PictureShelf {
    /// Nothing yet.
    pub const fn new(library: Arc<ContentLibrary>) -> Self {
        Self {
            library,
            files: BTreeMap::new(),
            thumbnails: BTreeMap::new(),
        }
    }

    /// The scene of a file, without its pictures, unless it cannot be read.
    pub fn scene(&mut self, file: &AssetReference) -> Option<&SceneFile> {
        self.file(file).map(|file| &file.scene)
    }

    /// Positions of the pictures that a piece shows.
    pub fn pictures_of(&mut self, piece: &PieceName) -> BTreeSet<usize> {
        let file = self.file(&piece.file);
        file.map(|file| file.scene.pictures_of(piece.piece))
            .unwrap_or_default()
    }

    /// The pictures of a file, with their positions.
    pub fn names(&mut self, file: &AssetReference) -> Vec<PictureName> {
        let count = self.file(file).map_or(0, |known| known.pictures.len());
        let positions = 0..count;
        let name = |position| PictureName {
            file: file.clone(),
            position,
        };
        positions.map(name).collect()
    }

    /// A picture as the draft shows it.
    pub fn picture(&mut self, name: &PictureName, draft: &EditDraft) -> Option<ShelvedPicture> {
        let known = self.file(&name.file)?.pictures.get(name.position)?;
        let new = draft.changes.pictures.get(name);
        Some(ShelvedPicture {
            original: Arc::clone(&known.original),
            shown: Arc::clone(new.unwrap_or(&known.shown)),
        })
    }

    /// Shows the picture of the disc again.
    pub fn restore(&mut self, name: &PictureName, draft: &mut EditDraft) {
        let Some(known) = self
            .file(&name.file)
            .and_then(|file| file.pictures.get(name.position))
        else {
            return;
        };
        let pictures = &mut draft.changes.pictures;
        if known.is_replaced() {
            pictures.set(name.clone(), Arc::clone(&known.original));
        } else {
            pictures.remove(name);
        }
        draft.files.remove(name);
    }

    /// A small copy of a picture for the panels.
    pub fn thumbnail(
        &mut self,
        context: &Context,
        name: &PictureName,
        picture: &Arc<TextureImage>,
    ) -> &TextureHandle {
        let is_known = |known: &Thumbnail| Arc::ptr_eq(&known.picture, picture);
        if !self.thumbnails.get(name).is_some_and(is_known) {
            let texture = context.load_texture(THUMBNAIL, small_copy(picture), TextureOptions::LINEAR);
            let picture = Arc::clone(picture);
            self.thumbnails
                .insert(name.clone(), Thumbnail { picture, texture });
        }
        &self.thumbnails[name].texture
    }

    fn file(&mut self, file: &AssetReference) -> Option<&ShelvedFile> {
        let library = &self.library;
        let read = self.files.entry(file.clone()).or_insert_with(|| {
            ShelvedFile::read(library, file)
                .inspect_err(|error| warn!("{file} cannot be read for the editor: {error}"))
                .ok()
        });
        read.as_ref()
    }
}

impl ShelvedFile {
    fn read(library: &ContentLibrary, file: &AssetReference) -> Result<Self, ModelError> {
        let mut scene: SceneFile = library.model(file)?;
        let original: SceneFile = library.assets.decode(file)?;
        let shown = std::mem::take(&mut scene.model.textures);
        let pictures = original.model.textures.into_iter().zip(shown);
        let pictures = pictures.map(|(original, shown)| {
            let is_same = original == shown;
            let original = Arc::new(original);
            ShelvedPicture {
                shown: if is_same {
                    Arc::clone(&original)
                } else {
                    Arc::new(shown)
                },
                original,
            }
        });
        Ok(Self {
            pictures: pictures.collect(),
            scene,
        })
    }
}

impl std::fmt::Debug for Thumbnail {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Thumbnail")
            .field("texture", &self.texture.id())
            .finish_non_exhaustive()
    }
}

/// A copy of a picture that no side of the panels is too small for.
/// The transparent pixels do not change the colour of the others.
fn small_copy(picture: &TextureImage) -> ColorImage {
    let TextureImage { width, height, .. } = *picture;
    let whole = [width, height].map(|side| side as usize);
    let pixels = (picture.pixels.len() == whole[0] * whole[1] * size_of::<Color32>()).then(|| {
        let shown = ColorImage::from_rgba_unmultiplied(whole, &picture.pixels);
        shown.pixels().iter().flat_map(Color32::to_array).collect()
    });
    let pixels =
        pixels.and_then(|pixels: Vec<_>| ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, pixels));
    let longest = width.max(height).max(1);
    let share = f64::from(THUMBNAIL_SIDE.min(longest)) / f64::from(longest);
    let [width, height] = [width, height].map(|side| ((f64::from(side) * share).round() as u32).max(1));
    let copy = pixels.map(|pixels| thumbnail(&pixels, width, height).into_raw());
    let size = [width, height].map(|side| side as usize);
    copy.map_or_else(ColorImage::default, |copy| {
        ColorImage::from_rgba_premultiplied(size, &copy)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_copy_keeps_the_shape_of_its_picture() {
        let picture =
            |width, height| TextureImage::new(width, height, vec![255; (width * height * 4) as usize]);
        assert_eq!(small_copy(&picture(768, 384)).resolution(), [192, 96]);
        assert_eq!(small_copy(&picture(16, 8)).resolution(), [16, 8]);
        assert_eq!(small_copy(&picture(1024, 1)).resolution(), [192, 1]);
        assert_eq!(
            small_copy(&TextureImage::new(4, 4, Vec::new())).resolution(),
            [0, 0]
        );
    }

    #[test]
    fn the_hidden_colour_of_the_transparent_pixels_stays_hidden() {
        let columns = [[255, 0, 159, 0], [100, 100, 100, 255]];
        let row = columns.concat().repeat(THUMBNAIL_SIDE as usize);
        let copy = small_copy(&TextureImage::new(THUMBNAIL_SIDE * 2, 1, row));
        let shown: BTreeSet<_> = copy.pixels().iter().map(Color32::to_array).collect();
        assert_eq!(shown, BTreeSet::from([[50, 50, 50, 128]]));
    }
}
