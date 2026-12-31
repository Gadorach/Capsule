use glam::Vec2;

use super::SceneFile;
use super::flat_scene::{CORNERS, TRIANGLES};
use crate::mesh::{Mesh, MeshShapes, Vertex};
use crate::model::Model;
use crate::texture::TextureImage;

/// A rectangle of a flat piece, X to the right and Y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatArea {
    /// Its lower left corner.
    pub least: Vec2,
    /// Its upper right corner.
    pub greatest: Vec2,
}

impl FlatArea {
    /// The same rectangle, `margin` farther on each side.
    #[must_use]
    pub fn with_margin(self, margin: f32) -> Self {
        Self {
            least: self.least - margin,
            greatest: self.greatest + margin,
        }
    }

    /// Its width and its height.
    #[must_use]
    pub fn size(&self) -> Vec2 {
        self.greatest - self.least
    }
}

impl SceneFile {
    /// What a flat piece covers, or nothing when it has no surface.
    #[must_use]
    pub fn flat_area(&self, piece: usize) -> Option<FlatArea> {
        let vertices = &self.surface_of(piece)?.vertices;
        let places = vertices.iter().map(|vertex| vertex.position.truncate());
        let areas = places.map(|place| FlatArea {
            least: place,
            greatest: place,
        });
        areas.reduce(|area, place| FlatArea {
            least: area.least.min(place.least),
            greatest: area.greatest.max(place.greatest),
        })
    }

    /// A model whose only surface takes the place of a flat piece and shows a picture on `area`, moved by the same joint
    /// of the scene.
    ///
    /// The picture is counted as the one it replaces.
    #[must_use]
    pub fn covered_piece(&self, piece: usize, picture: TextureImage, area: FlatArea) -> Option<Model> {
        let surface = self.surface_of(piece)?;
        let first = *surface.vertices.first()?;
        let material = self.model.materials.get(surface.material)?.with_only_picture();
        let upper_left = Vec2::new(area.least.x, area.greatest.y);
        let vertices = CORNERS.map(|corner| Vertex {
            position: (upper_left + corner * area.size() * Vec2::new(1.0, -1.0)).extend(first.position.z),
            coordinates: corner,
            ..first
        });
        let mesh = Mesh {
            material: 0,
            vertices: vertices.into(),
            indices: TRIANGLES.into(),
            shapes: MeshShapes::default(),
            ..surface.clone()
        };
        let replaced = self.model.textures.get(self.picture_position(piece)?)?;
        Some(Model {
            meshes: vec![mesh],
            materials: vec![material],
            textures: vec![picture.in_place_of(replaced)],
            ..Model::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::PictureFile;

    #[test]
    fn a_picture_covers_more_than_the_piece_it_replaces() {
        let picture = |width, height| TextureImage::new(width, height, Vec::new());
        let scene = SceneFile::from_pictures(PictureFile {
            pictures: vec![picture(8, 4), picture(16, 12)],
        });
        let area = scene.flat_area(1).expect("a surface");
        assert_eq!(
            (area.least, area.greatest),
            (Vec2::new(0.0, -12.0), Vec2::new(16.0, 0.0))
        );
        let wide = area.with_margin(2.0);
        assert_eq!(wide.size(), Vec2::new(20.0, 16.0));
        let model = scene
            .covered_piece(1, picture(60, 48), wide)
            .expect("the piece exists");
        let [mesh] = &model.meshes[..] else {
            panic!("{} surfaces", model.meshes.len());
        };
        assert_eq!((mesh.material, mesh.joint, mesh.part), (0, 1, 1));
        assert_eq!(mesh.vertices[0].position.truncate(), Vec2::new(-2.0, 2.0));
        assert_eq!(mesh.vertices[2].position.truncate(), Vec2::new(18.0, -14.0));
        assert_eq!(mesh.vertices[2].coordinates, Vec2::ONE);
        assert_eq!(model.materials[0].layers[0].texture, 0);
        assert!(model.textures[0].is_finer());
        assert_eq!(scene.covered_piece(2, picture(1, 1), wide), None);
        assert_eq!(scene.flat_area(2), None);
    }
}
