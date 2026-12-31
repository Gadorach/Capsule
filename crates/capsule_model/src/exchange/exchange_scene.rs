use super::{
    ExchangeLight, ExchangeMaterial, ExchangeMovement, ExchangeNode, ExchangePicture, ExchangeSurface,
};
use crate::DecodeError;
use crate::fbx_file::FbxReader;
use crate::gltf_file::GltfReader;
use crate::interchange::SceneFormat;
use crate::source::SourceFile;

/// What a modelling program has stored in a file: Y is up, and a metre is as long as a unit of the game.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ExchangeScene {
    /// The nodes, parents before children, each one followed by all that hangs from it.
    pub(crate) nodes: Vec<ExchangeNode>,
    /// What is seen.
    pub(crate) surfaces: Vec<ExchangeSurface>,
    /// How the surfaces look.
    pub(crate) materials: Vec<ExchangeMaterial>,
    /// What the materials show.
    pub(crate) pictures: Vec<ExchangePicture>,
    /// What lights the surfaces.
    pub(crate) lights: Vec<ExchangeLight>,
    /// How the nodes move.
    pub(crate) movements: Vec<ExchangeMovement>,
}

impl ExchangeScene {
    /// Whether a file comes from a modelling program.
    pub(crate) fn recognises(content: &[u8]) -> bool {
        Self::format(content).is_some()
    }

    /// The format of a file, when it comes from a modelling program.
    pub(crate) fn format(content: &[u8]) -> Option<SceneFormat> {
        if GltfReader::recognises(content) {
            Some(SceneFormat::Glb)
        } else {
            FbxReader::recognises(content).then_some(SceneFormat::Fbx)
        }
    }

    /// Reads a file, or nothing when it does not come from a modelling program.
    pub(crate) fn read(file: &SourceFile<'_>) -> Result<Option<Self>, DecodeError> {
        match Self::format(file.content) {
            Some(SceneFormat::Glb) => GltfReader::new(file)?.scene().map(Some),
            Some(SceneFormat::Fbx) => FbxReader::new(file)?.scene().map(Some),
            Some(SceneFormat::Arc) | None => Ok(None),
        }
    }
}
