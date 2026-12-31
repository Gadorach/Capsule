use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_model::model::{Model, Repaintable as _};
use capsule_model::texture::TextureImage;

/// A picture of a file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PictureName {
    /// The file, in its own colours.
    pub file: AssetReference,
    /// Position of the picture among those of the file.
    pub position: usize,
}

/// Pictures that take the place of those of the files since the content has been read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NewPictures(BTreeMap<PictureName, Arc<TextureImage>>);

impl NewPictures {
    /// Gives a picture the place of another one.
    pub fn set(&mut self, name: PictureName, picture: Arc<TextureImage>) {
        self.0.insert(name, picture);
    }

    /// The picture that takes the place of another one, if any does.
    pub fn get(&self, name: &PictureName) -> Option<&Arc<TextureImage>> {
        self.0.get(name)
    }

    /// Gives a picture of a file its place back.
    pub fn remove(&mut self, name: &PictureName) {
        self.0.remove(name);
    }

    /// The pictures of the files that do not have the same one at their place as in another set.
    pub fn changes_since<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = &'a PictureName> {
        let differs = |(name, picture): &(&PictureName, &Arc<TextureImage>), set: &Self| {
            set.get(name).is_none_or(|other| !Arc::ptr_eq(picture, other))
        };
        let gone = other.0.iter().filter(|(name, _)| !self.0.contains_key(*name));
        let changed = self.0.iter().filter(move |named| differs(named, other));
        gone.chain(changed).map(|(name, _)| name)
    }

    /// The model of a file with its new pictures, or nothing when it has none.
    pub fn repainted(&self, file: &AssetReference, model: &Model) -> Option<Model> {
        let mut pictures = self
            .0
            .iter()
            .filter(|(name, _)| name.file.is_file_of(file))
            .peekable();
        pictures.peek()?;
        let mut model = model.clone();
        for (name, picture) in pictures {
            model.repaint(name.position, TextureImage::clone(picture));
        }
        Some(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(file: &str, position: usize) -> PictureName {
        PictureName {
            file: AssetReference::whole(file.to_owned().try_into().expect("a name")),
            position,
        }
    }

    #[test]
    fn a_file_is_only_repainted_with_its_own_pictures() {
        let model = Model {
            textures: vec![TextureImage::new(8, 4, Vec::new()); 2],
            ..Model::default()
        };
        let mut pictures = NewPictures::default();
        pictures.set(
            name("title.arc", 1),
            Arc::new(TextureImage::new(32, 16, Vec::new())),
        );
        let title = name("title.arc", 0).file;
        let repainted = pictures.repainted(&title, &model).expect("a new picture");
        assert_eq!(
            repainted
                .textures
                .iter()
                .map(|picture| picture.width)
                .collect::<Vec<_>>(),
            [8, 32]
        );
        assert_eq!(pictures.repainted(&name("garage.arc", 0).file, &model), None);
    }

    #[test]
    fn the_pictures_that_change_are_known() {
        let picture = |width| Arc::new(TextureImage::new(width, 1, Vec::new()));
        let mut before = NewPictures::default();
        before.set(name("title.arc", 1), picture(1));
        let mut after = before.clone();
        assert_eq!(after.changes_since(&before).count(), 0);
        after.set(name("garage.arc", 0), picture(1));
        let changed = |first: &NewPictures, second: &NewPictures| {
            let names = first.changes_since(second);
            names
                .map(|name| name.file.file.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(changed(&after, &before), ["garage.arc"]);
        assert_eq!(changed(&before, &after), ["garage.arc"]);
        after.set(name("title.arc", 1), picture(1));
        assert_eq!(changed(&after, &before), ["garage.arc", "title.arc"]);
    }
}
