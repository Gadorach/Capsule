use glam::{UVec2, Vec2};

use super::picture_scene::picture_material;
use super::{FlatPiece, PictureAnchor, SceneFile, flat_scene};
use crate::material::BlendMode;
use crate::texture::TextureImage;

/// A part of a picture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PictureArea {
    /// Its upper left corner.
    pub corner: UVec2,
    /// Its width and its height.
    pub size: UVec2,
}

impl SceneFile {
    /// A scene whose only piece is a part of the picture on a piece of this one, a pixel being as large as a unit.
    ///
    /// The transparent pixels let see what is behind them.
    #[must_use]
    pub fn picture_area(&self, piece: usize, area: PictureArea, anchor: PictureAnchor) -> Option<Self> {
        let picture = self.picture_of(piece)?;
        let whole = picture.counted_size();
        let shown = FlatPiece {
            size: area.size.as_vec2(),
            anchor,
            corners: [area.corner, area.corner + area.size].map(|corner| corner.as_vec2() / whole),
            material: 0,
        };
        let material = picture_material(BlendMode::Alpha, 0);
        Some(flat_scene(&[shown], vec![material], vec![picture.clone()]))
    }

    /// A scene whose only piece is a picture, `density` pixels being as large as a unit.
    ///
    /// What is behind the picture is seen through its holes.
    #[must_use]
    pub fn from_picture(picture: TextureImage, density: f32, anchor: PictureAnchor) -> Self {
        let shown = FlatPiece {
            size: picture.counted_size() / density,
            anchor,
            corners: [Vec2::ZERO, Vec2::ONE],
            material: 0,
        };
        let blend = if picture.has_holes() {
            BlendMode::Alpha
        } else {
            BlendMode::Opaque
        };
        let material = picture_material(blend, 0);
        flat_scene(&[shown], vec![material], vec![picture])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::PictureFile;

    #[test]
    fn a_part_of_a_picture_is_as_large_as_its_pixels() {
        let scene = SceneFile::from_pictures(PictureFile {
            pictures: vec![TextureImage::new(64, 32, Vec::new())],
        });
        let area = PictureArea {
            corner: UVec2::new(16, 8),
            size: UVec2::new(32, 8),
        };
        let corners = |anchor| {
            let part = scene.picture_area(0, area, anchor).expect("a picture");
            part.model.meshes[0].vertices.clone()
        };
        let vertices = corners(PictureAnchor::Corner);
        assert_eq!(vertices[0].coordinates, Vec2::new(0.25, 0.25));
        assert_eq!(vertices[2].coordinates, Vec2::new(0.75, 0.5));
        assert_eq!(vertices[2].position.truncate(), Vec2::new(32.0, -8.0));
        let vertices = corners(PictureAnchor::Middle);
        assert_eq!(vertices[0].position.truncate(), Vec2::new(-16.0, 4.0));
        assert_eq!(vertices[2].position.truncate(), Vec2::new(16.0, -4.0));
        assert!(scene.picture_area(1, area, PictureAnchor::Corner).is_none());
    }

    #[test]
    fn a_finer_picture_is_not_larger() {
        let picture = TextureImage::new(64, 32, Vec::new());
        let scene = SceneFile::from_picture(picture, 4.0, PictureAnchor::Side);
        let vertices = &scene.model.meshes[0].vertices;
        assert_eq!(vertices[0].position.truncate(), Vec2::new(0.0, 4.0));
        assert_eq!(vertices[2].position.truncate(), Vec2::new(16.0, -4.0));
    }

    #[test]
    fn a_picture_with_holes_lets_what_is_behind_it_be_seen() {
        let blend = |alpha| {
            let picture = TextureImage::new(2, 1, vec![9, 9, 9, u8::MAX, 9, 9, 9, alpha]);
            let scene = SceneFile::from_picture(picture, 1.0, PictureAnchor::Corner);
            assert_eq!(scene.pieces.len(), 1);
            scene.model.materials[0].blend
        };
        assert_eq!((blend(u8::MAX), blend(40)), (BlendMode::Opaque, BlendMode::Alpha));
    }
}
