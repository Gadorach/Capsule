use super::Model;
use crate::texture::TextureImage;

/// What a model file can hold, whose pictures can be replaced.
pub trait Repaintable {
    /// The model that has the pictures.
    fn painted(&mut self) -> &mut Model;

    /// Replaces the picture at a position, and tells whether there is one there.
    fn repaint(&mut self, position: usize, picture: TextureImage) -> bool {
        let Some(replaced) = self.painted().textures.get_mut(position) else {
            return false;
        };
        *replaced = picture.in_place_of(replaced);
        true
    }
}

impl Repaintable for Model {
    fn painted(&mut self) -> &mut Model {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_picture_that_exists_is_replaced() {
        let mut model = Model {
            textures: vec![TextureImage::new(8, 4, Vec::new())],
            ..Model::default()
        };
        let sharp = TextureImage::new(32, 16, vec![7]);
        assert!(model.repaint(0, sharp.clone()));
        assert!(!model.repaint(1, sharp));
        let [picture] = &model.textures[..] else {
            panic!("{:?}", model.textures);
        };
        assert_eq!((picture.width, picture.grid), (32, [8, 4]));
        assert_eq!(picture.pixels, [7]);
    }
}
