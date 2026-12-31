use std::collections::BTreeMap;

use capsule_model::edit::{
    AddedMaterial, AddedSurface, Fingerprint, ImageEdit, LookEdit, MaterialEdit, ModelEdit, PartEdit,
    SurfaceLookEdit,
};
use serde::{Deserialize, Serialize};

use super::edit_arrays::EditArrays;
use super::image_name::ImageName;
use crate::asset::AssetName;
use crate::definition::common::ListPosition;

/// What is written of the changes of a model for people to read.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct EditSheet {
    /// The file of the arrays, beside this one, or nothing when there are none.
    #[serde(alias = "geometry", skip_serializing_if = "Option::is_none")]
    pub(super) arrays: Option<AssetName>,
    /// What tells the surfaces it is for from others.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) made_on: BTreeMap<ListPosition, Fingerprint>,
    /// The surfaces that are not held or seen as before.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) surfaces: BTreeMap<ListPosition, SurfaceLookEdit>,
    /// The surfaces that are added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) added: Vec<AddedSurface>,
    /// The joints that have changed and those that are added, by their part.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) joints: BTreeMap<ListPosition, PartEdit>,
    /// The materials that have changed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) materials: BTreeMap<ListPosition, MaterialEdit>,
    /// The materials that are added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) added_materials: Vec<AddedMaterial>,
    /// The images that have a name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) images: BTreeMap<ListPosition, ImageName>,
    /// The images that are added.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) added_images: Vec<ImageName>,
}

impl EditSheet {
    /// What people read of some changes, and what programs only do.
    pub(super) fn of(edit: &ModelEdit) -> (Self, EditArrays) {
        let look = &edit.look;
        let named = |image: &ImageEdit| ImageName {
            name: image.name.clone(),
        };
        let names = look.images.iter().filter(|(_, image)| image.name.is_some());
        let pictures = look.images.iter();
        let pictures = pictures.filter_map(|(position, image)| Some((*position, image.picture.clone()?)));
        let added = look.added_images.iter();
        let sheet = Self {
            arrays: None,
            made_on: by_position(&edit.made_on),
            surfaces: by_position(&edit.surfaces),
            added: edit.added.clone(),
            joints: by_position(&edit.joints),
            materials: by_position(&look.materials),
            added_materials: look.added_materials.clone(),
            images: names
                .map(|(position, image)| (ListPosition(*position), named(image)))
                .collect(),
            added_images: look.added_images.iter().map(named).collect(),
        };
        let arrays = EditArrays {
            geometry: edit.geometry.clone(),
            pictures: pictures.collect(),
            added_pictures: added.filter_map(|image| image.picture.clone()).collect(),
            movements: edit.movements.clone(),
        };
        (sheet, arrays)
    }

    /// The changes, with what programs only read of them.
    pub(super) fn edit(self, arrays: EditArrays) -> ModelEdit {
        let mut images: BTreeMap<usize, ImageEdit> = BTreeMap::new();
        for (position, picture) in arrays.pictures {
            images.entry(position).or_default().picture = Some(picture);
        }
        for (position, image) in self.images {
            images.entry(position.0).or_default().name = image.name;
        }
        let mut pictures = arrays.added_pictures.into_iter();
        let added = self.added_images.into_iter().map(|image| ImageEdit {
            name: image.name,
            picture: pictures.next(),
        });
        ModelEdit {
            made_on: positions(self.made_on),
            surfaces: positions(self.surfaces),
            added: self.added,
            geometry: arrays.geometry,
            joints: positions(self.joints),
            look: LookEdit {
                materials: positions(self.materials),
                added_materials: self.added_materials,
                images,
                added_images: added.collect(),
            },
            movements: arrays.movements,
        }
    }
}

/// Entries whose positions can be written.
fn by_position<T: Clone>(entries: &BTreeMap<usize, T>) -> BTreeMap<ListPosition, T> {
    let entries = entries.iter();
    entries
        .map(|(position, entry)| (ListPosition(*position), entry.clone()))
        .collect()
}

/// Entries whose positions have been read.
fn positions<T>(entries: BTreeMap<ListPosition, T>) -> BTreeMap<usize, T> {
    entries
        .into_iter()
        .map(|(position, entry)| (position.0, entry))
        .collect()
}
