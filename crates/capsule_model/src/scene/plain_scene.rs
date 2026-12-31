use glam::Vec2;

use super::picture_scene::picture_material;
use super::{FlatPiece, PictureAnchor, SceneFile, flat_scene};
use crate::material::{BlendMode, ColourSource};
use crate::mesh::Vertex;
use crate::texture::TextureImage;

/// The only pixel of a plain surface, which every colour can paint.
const WHITE: [u8; 4] = [u8::MAX; 4];

impl TextureImage {
    /// A white pixel.
    #[must_use]
    pub fn white() -> Self {
        Self::new(1, 1, WHITE.to_vec())
    }
}

impl SceneFile {
    /// A scene whose only piece is a white square as large as a unit, to be painted and stretched.
    #[must_use]
    pub fn plain() -> Self {
        let square = FlatPiece {
            size: Vec2::ONE,
            anchor: PictureAnchor::Corner,
            corners: [Vec2::ZERO, Vec2::ONE],
            material: 0,
        };
        let material = picture_material(BlendMode::Alpha, 0);
        flat_scene(&[square], vec![material], vec![TextureImage::white()])
    }

    /// The same square, whose opacity goes evenly from the one of its top to the one of its bottom.
    #[must_use]
    pub fn shade(top: u8, bottom: u8) -> Self {
        let mut scene = Self::plain();
        let opacity = |height: f32| f32::from(if height < 0.0 { bottom } else { top }) / f32::from(u8::MAX);
        for mesh in &mut scene.model.meshes {
            let vertices = mesh.vertices.iter().map(|vertex| Vertex {
                colour: vertex.colour.with_w(opacity(vertex.position.y)),
                ..*vertex
            });
            mesh.vertices = vertices.collect();
        }
        for material in &mut scene.model.materials {
            material.alpha_source = ColourSource::Vertex;
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_surface_is_one_unit_of_white() {
        let scene = SceneFile::plain();
        assert_eq!(scene.pieces.len(), 1);
        let corner = scene.model.meshes[0].vertices[2].position;
        assert_eq!(corner.truncate(), Vec2::new(1.0, -1.0));
        assert_eq!(scene.model.textures[0].pixels, [u8::MAX; 4]);
    }

    #[test]
    fn a_shade_is_not_as_opaque_at_its_top_as_at_its_bottom() {
        let scene = SceneFile::shade(u8::MAX, 0);
        for vertex in &*scene.model.meshes[0].vertices {
            assert_eq!(vertex.colour.w, 1.0 + vertex.position.y);
        }
        assert_eq!(scene.model.materials[0].alpha_source, ColourSource::Vertex);
    }
}
