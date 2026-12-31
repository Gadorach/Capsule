use std::collections::{BTreeMap, BTreeSet};

use capsule_model::edit::{Fingerprint, ModelGeometry, MovementEdit, MovementOwner, TrackEdit, TrackPlace};
use capsule_model::texture::TextureImage;
use serde::Deserialize;

use super::edit_arrays::EditArrays;

/// The arrays of a file whose movements only change the joints.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub(super) struct JointArrays {
    pub(super) geometry: ModelGeometry,
    pub(super) pictures: BTreeMap<usize, TextureImage>,
    pub(super) added_pictures: Vec<TextureImage>,
    pub(super) movements: BTreeMap<MovementOwner, JointMovementEdit>,
}

/// What such a file has of a movement.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
pub(super) struct JointMovementEdit {
    pub(super) name: Option<String>,
    pub(super) source: Option<MovementOwner>,
    pub(super) made_on: Option<Fingerprint>,
    pub(super) is_removed: bool,
    pub(super) length: Option<f32>,
    pub(super) left_paths: BTreeSet<usize>,
    pub(super) tracks: BTreeMap<TrackPlace, TrackEdit>,
}

impl From<JointArrays> for EditArrays {
    fn from(arrays: JointArrays) -> Self {
        let movements = arrays.movements.into_iter();
        Self {
            geometry: arrays.geometry,
            pictures: arrays.pictures,
            added_pictures: arrays.added_pictures,
            movements: movements.map(|(owner, edit)| (owner, edit.into())).collect(),
        }
    }
}

impl From<JointMovementEdit> for MovementEdit {
    fn from(edit: JointMovementEdit) -> Self {
        Self {
            name: edit.name,
            source: edit.source,
            made_on: edit.made_on,
            is_removed: edit.is_removed,
            length: edit.length,
            left_paths: edit.left_paths,
            tracks: edit.tracks,
            ..Self::default()
        }
    }
}
