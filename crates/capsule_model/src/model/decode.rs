use std::sync::Arc;

use super::Model;
use crate::DecodeError;
use crate::hsd::Archive;
use crate::light::{Fog, decode_lights};
use crate::material::{ImageSharing, MaterialDecoder};
use crate::mesh::{Mesh, MeshDecoder};
use crate::skeleton::{Skeleton, SkeletonDecoder, joint_slots};

/// What the files of the game call their scene.
pub(crate) const SCENE_SYMBOL: &str = "scene_data";

/// Decodes the parts of a scene, and keeps what is needed to find their animations.
pub(crate) struct ModelDecoder<'a> {
    pub(crate) archive: &'a Archive<'a>,
    /// Position of the description of the scene.
    pub(crate) scene: usize,
    /// Position of the description of each part.
    pub(crate) parts: Vec<usize>,
    pub(crate) skeleton: SkeletonDecoder<'a>,
    pub(crate) materials: MaterialDecoder<'a>,
    /// The meshes, each with its position in the file.
    meshes: Vec<(usize, Mesh)>,
}

impl<'a> ModelDecoder<'a> {
    pub(crate) fn new(archive: &'a Archive<'a>) -> Result<Self, DecodeError> {
        Self::decode(archive, |_| true, ImageSharing::Original)
    }

    /// Keep joint numbering intact, but skip the surfaces and pictures of
    /// the parts that a menu will not display.
    pub(crate) fn selected(
        archive: &'a Archive<'a>,
        includes: impl Fn(usize) -> bool,
    ) -> Result<Self, DecodeError> {
        Self::decode(archive, includes, ImageSharing::All)
    }

    pub(crate) fn shared_images(archive: &'a Archive<'a>) -> Result<Self, DecodeError> {
        Self::decode(archive, |_| true, ImageSharing::Compressed)
    }

    pub(super) fn decode(
        archive: &'a Archive<'a>,
        includes: impl Fn(usize) -> bool,
        sharing: ImageSharing,
    ) -> Result<Self, DecodeError> {
        let scene = archive
            .symbols()
            .iter()
            .find(|symbol| symbol.name == SCENE_SYMBOL)
            .or_else(|| archive.symbols().first())
            .ok_or(DecodeError::MissingScene)?
            .offset;
        let list = archive.pointer(scene).ok_or(DecodeError::MissingScene)?;
        let mut skeleton = SkeletonDecoder::new(archive);
        let mut parts = Vec::new();
        for part in archive.pointer_array(list) {
            if let Some(root) = archive.pointer(part) {
                skeleton.add_part(root, parts.len())?;
                parts.push(part);
            }
        }
        let mut materials = MaterialDecoder::new(archive);
        materials.sharing = sharing;
        let meshes = MeshDecoder {
            archive,
            skeleton: &skeleton,
            materials: &mut materials,
        }
        .decode(includes)?;
        Ok(Self {
            archive,
            scene,
            parts,
            skeleton,
            materials,
            meshes,
        })
    }

    /// Position among the meshes of the one that is at `offset` in the file.
    pub(crate) fn mesh(&self, offset: usize) -> Option<usize> {
        self.meshes.iter().position(|(position, _)| *position == offset)
    }

    /// Where the meshes are in the file.
    pub(crate) fn mesh_offsets(&self) -> impl Iterator<Item = usize> {
        self.meshes.iter().map(|(offset, _)| *offset)
    }

    /// The model, once everything that needs its materials has been read.
    pub(crate) fn finish(self) -> Result<Model, DecodeError> {
        let joints = self.skeleton.joints;
        let body_joint_count = joints.iter().filter(|joint| joint.part == 0).count();
        Ok(Model {
            skeleton: Arc::new(Skeleton {
                slots: joint_slots(self.archive.wrapper(), body_joint_count),
                joints,
            }),
            meshes: self.meshes.into_iter().map(|(_, mesh)| mesh).collect(),
            materials: self.materials.materials,
            textures: self.materials.textures,
            lights: decode_lights(self.archive, self.scene)?,
            fog: Fog::read(self.archive, self.scene)?,
            part_count: self.parts.len(),
        })
    }
}
