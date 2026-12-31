use glam::{Vec2, Vec3, Vec4};

use super::picture_scene::picture_material;
use super::{FlatPiece, PictureAnchor, SceneFile, flat_scene};
use crate::material::{BlendMode, ColourCombine};
use crate::mesh::{JOINTS_PER_VERTEX, Vertex};
use crate::texture::TextureImage;
use crate::trail::RIBBON_PARTS;

/// Corners of the two triangles between a row of two vertices and the next one.
const TRIANGLES: [u32; 6] = [0, 1, 2, 1, 3, 2];
const ROW_VERTICES: u32 = 2;
const WHOLE_WEIGHT: [f32; JOINTS_PER_VERTEX] = [1.0, 0.0, 0.0, 0.0];

impl SceneFile {
    /// A scene whose only piece is a ribbon to be painted, `rows` being the places of its two edges on a picture, in pixels.
    ///
    /// Its vertices are at the origin, row after row, until others replace them.
    #[must_use]
    pub fn ribbon(picture: &TextureImage, rows: &[[Vec2; 2]]) -> Self {
        let mut material = picture_material(BlendMode::Alpha, 0);
        for layer in &mut material.layers {
            layer.colour = ColourCombine::Multiply;
        }
        let whole = FlatPiece {
            size: Vec2::ONE,
            anchor: PictureAnchor::Corner,
            corners: [Vec2::ZERO, Vec2::ONE],
            material: 0,
        };
        let mut scene = flat_scene(&[whole], vec![material], vec![picture.clone()]);
        let size = picture.counted_size();
        let steps = (rows.len() as u32).saturating_sub(1);
        if let Some(mesh) = scene.model.meshes.first_mut() {
            mesh.vertices = rows
                .iter()
                .flatten()
                .map(|place| Vertex {
                    position: Vec3::ZERO,
                    normal: Vec3::Z,
                    coordinates: place / size,
                    colour: Vec4::ONE,
                    joints: [0; JOINTS_PER_VERTEX],
                    weights: WHOLE_WEIGHT,
                })
                .collect();
            mesh.indices = (0..steps)
                .flat_map(|step| TRIANGLES.map(|corner| step * ROW_VERTICES + corner))
                .collect();
        }
        scene
    }

    /// The ribbon of a trail without picture.
    #[must_use]
    pub fn plain_ribbon() -> Self {
        Self::ribbon(&TextureImage::white(), &[[Vec2::ZERO; 2]; RIBBON_PARTS + 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ribbon_joins_its_rows_two_by_two() {
        let picture = TextureImage::new(16, 8, Vec::new());
        let row = |height: f32| [Vec2::new(4.0, height), Vec2::new(8.0, height)];
        let scene = SceneFile::ribbon(&picture, &[row(0.0), row(2.0), row(4.0)]);
        let mesh = &scene.model.meshes[0];
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(mesh.vertices[3].coordinates, Vec2::new(0.5, 0.25));
        assert_eq!(mesh.indices.len(), 12);
        assert_eq!(mesh.indices.iter().max(), Some(&5));
        assert_eq!(scene.model.materials[0].layers[0].colour, ColourCombine::Multiply);
    }
}
