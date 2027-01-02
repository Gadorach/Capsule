use std::sync::Arc;

use super::ModelDecoder;
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::hsd::Archive;
use crate::light::{Fog, SceneLight};
use crate::material::Material;
use crate::mesh::Mesh;
use crate::scene::SceneFile;
use crate::skeleton::Skeleton;
use crate::source::{Decode, SourceFile};
use crate::texture::TextureImage;

/// A model, its skeleton and its surfaces.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    /// Joints of every part.
    pub skeleton: Arc<Skeleton>,
    /// Surfaces of every part.
    pub meshes: Vec<Mesh>,
    /// Materials the surfaces refer to.
    pub materials: Vec<Material>,
    /// Images the materials refer to.
    pub textures: Vec<TextureImage>,
    /// Lights stored with the model.
    pub lights: Vec<SceneLight>,
    /// Haze stored with the model.
    pub fog: Option<Fog>,
    /// Number of parts, the body included.
    pub part_count: usize,
}

impl Decode for Model {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        if !file.edits.is_empty() {
            return Ok(SceneFile::decode(file)?.model);
        }
        match ExchangeScene::read(file)? {
            Some(scene) => scene.model(file),
            None => ModelDecoder::new(&Archive::whole(file.content)?)?.finish(),
        }
    }
}

impl Model {
    /// Load a read-only disc model, coalescing CMPR images that point to
    /// the same bytes. Texture numbers are local to this rendering copy.
    ///
    /// # Errors
    /// Fails if the model or its surfaces cannot be decoded.
    pub fn archive_shared_images(content: &[u8]) -> Result<Self, DecodeError> {
        ModelDecoder::shared_images(&Archive::whole(content)?)?.finish()
    }

    /// A read-only model with local texture numbers and only the requested
    /// surfaces. Joint and piece numbering is unchanged for collisions.
    ///
    /// # Errors
    /// Fails when the archive or a selected surface cannot be decoded.
    pub fn archive_surfaces(content: &[u8], pieces: &[usize]) -> Result<Self, DecodeError> {
        let archive = Archive::whole(content)?;
        ModelDecoder::decode(
            &archive,
            |i| pieces.contains(&i),
            crate::material::ImageSharing::Compressed,
        )?
        .finish()
    }

    /// Memory its surfaces and its images take, in bytes, the rest being small beside them.
    #[must_use]
    pub fn byte_count(&self) -> usize {
        let meshes = self.meshes.iter().map(Mesh::byte_count);
        let textures = self.textures.iter().map(|texture| texture.pixels.len());
        meshes.chain(textures).sum()
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3, Vec4};

    use super::*;
    use crate::mesh::{FaceCulling, MeshShapes, Vertex};

    #[test]
    fn a_model_takes_the_room_of_its_corners_and_of_its_images() {
        let vertex = Vertex {
            position: Vec3::ZERO,
            normal: Vec3::Y,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [0; _],
            weights: [0.25; _],
        };
        let model = Model {
            meshes: vec![Mesh {
                part: 0,
                joint: 0,
                material: 0,
                culling: FaceCulling::Back,
                vertices: vec![vertex; 2],
                indices: vec![0; 3],
                shapes: MeshShapes {
                    forms: vec![vec![Vec3::ZERO; 2]; 5],
                },
            }],
            textures: vec![TextureImage::new(10, 10, vec![0; 400])],
            ..Model::default()
        };
        assert_eq!(
            model.byte_count(),
            2 * size_of::<Vertex>() + 3 * 4 + 10 * 12 + 400
        );
        assert_eq!(Model::default().byte_count(), 0);
    }
}
