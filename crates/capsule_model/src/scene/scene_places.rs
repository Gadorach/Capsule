use std::collections::HashMap;

use super::decode::SET_MOVEMENTS;
use crate::model::ModelDecoder;

/// Where what a scene is made of is in its file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ScenePlaces {
    /// The pieces.
    pub(crate) pieces: Vec<usize>,
    /// The joints of the whole skeleton.
    pub(crate) joints: Vec<usize>,
    /// The surfaces.
    pub(crate) surfaces: Vec<usize>,
    /// The position in the model of the material that is at a place.
    pub(crate) materials: HashMap<usize, usize>,
    /// The position in the model of the image that is at a place.
    pub(crate) images: HashMap<usize, usize>,
    /// The movements of each piece.
    pub(crate) movements: Vec<Vec<usize>>,
}

impl ScenePlaces {
    /// The places in a file that has been decoded.
    pub(super) fn of(model: &ModelDecoder<'_>) -> Self {
        let movements = model.parts.iter().map(|part| {
            let list = model.archive.pointer(part + SET_MOVEMENTS).into_iter();
            list.flat_map(|list| model.archive.pointer_array(list)).collect()
        });
        Self {
            pieces: model.parts.clone(),
            joints: model.skeleton.order.clone(),
            surfaces: model.mesh_offsets().collect(),
            materials: model.materials.material_offsets().collect(),
            images: model.materials.image_offsets().collect(),
            movements: movements.collect(),
        }
    }
}
