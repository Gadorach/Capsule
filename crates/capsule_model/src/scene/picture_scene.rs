use glam::{Affine2, Vec2};

use super::{FlatPiece, PictureAnchor, SceneFile, flat_material, flat_scene};
use crate::material::{
    AlphaCombine, BlendMode, ColourCombine, LayerTarget, Material, TextureCoordinates, TextureLayer,
};
use crate::texture::{PictureFile, TextureImage, TextureWrap};

impl SceneFile {
    /// A scene with a piece for each picture of a file, a pixel being as large as a unit.
    ///
    /// The pictures hide what is behind them.
    #[must_use]
    pub fn from_pictures(file: PictureFile) -> Self {
        let textures = 0..file.pictures.len();
        let materials = textures
            .map(|texture| picture_material(BlendMode::Opaque, texture))
            .collect();
        let pieces: Vec<_> = file.pictures.iter().enumerate().map(picture_piece).collect();
        flat_scene(&pieces, materials, file.pictures)
    }
}

fn picture_piece((position, picture): (usize, &TextureImage)) -> FlatPiece {
    FlatPiece {
        size: picture.counted_size(),
        anchor: PictureAnchor::Corner,
        corners: [Vec2::ZERO, Vec2::ONE],
        material: position,
    }
}

/// The material that shows a picture in the colours its actor is given, as it is without any.
///
/// The transparency of the picture only counts when it is mixed with what is behind.
pub(super) fn picture_material(blend: BlendMode, texture: usize) -> Material {
    flat_material(
        blend,
        TextureLayer {
            texture,
            coordinates: TextureCoordinates::Surface,
            placement: Affine2::IDENTITY,
            wrap: [TextureWrap::Clamp; 2],
            target: LayerTarget::Diffuse,
            colour: ColourCombine::Multiply,
            alpha: if blend == BlendMode::Opaque {
                AlphaCombine::Keep
            } else {
                AlphaCombine::Multiply
            },
            amount: 1.0,
            recolouring: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_picture_is_a_piece_as_large_as_its_pixels() {
        let picture = |width, height| TextureImage::new(width, height, Vec::new());
        let scene = SceneFile::from_pictures(PictureFile {
            pictures: vec![picture(8, 4), picture(640, 448)],
        });
        assert_eq!(scene.pieces.len(), 2);
        assert_eq!(scene.pieces[1].first_joint, 1);
        let mesh = &scene.model.meshes[1];
        assert_eq!((mesh.part, mesh.joint, mesh.material), (1, 1, 1));
        assert_eq!(mesh.vertices[0].position, Vec3::ZERO);
        assert_eq!(mesh.vertices[2].position, Vec3::new(640.0, -448.0, 0.0));
        assert_eq!(mesh.vertices[2].coordinates, Vec2::ONE);
    }

    #[test]
    fn a_picture_takes_the_colour_of_its_actor() {
        let material = picture_material(BlendMode::Alpha, 0);
        assert_eq!(material.diffuse, Vec3::ONE);
        assert_eq!(material.layers[0].colour, ColourCombine::Multiply);
    }
}
