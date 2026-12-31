use std::collections::HashMap;

use capsule_model::interchange::NamedScene;

use super::names::{joint_name, material_name, surface_name, texture_name};
use crate::document::ModelDocument;

/// Digits that a modelling program adds after a dot to a name it already has.
const COPY_DIGITS: usize = 3;

/// Finds what a model is made of by the names it has in a file.
#[derive(Debug, Clone, Default)]
pub(super) struct KnownNames {
    /// The joints, with the part of each one.
    joints: HashMap<String, (usize, usize)>,
    surfaces: HashMap<String, usize>,
    materials: HashMap<String, usize>,
    textures: HashMap<String, usize>,
}

impl KnownNames {
    /// The names of what is still in a model: those of the positions, then those of the player, which win.
    pub(super) fn of(document: &ModelDocument) -> Self {
        let mut known = Self::default();
        for (part, own) in document.parts.iter().enumerate() {
            let joints = own
                .joints
                .iter()
                .enumerate()
                .filter(|(_, joint)| !joint.is_removed);
            let usual = joints
                .clone()
                .map(|(joint, _)| (joint_name(part, joint), (part, joint)));
            known.joints.extend(usual);
            let own = joints.filter_map(|(joint, own)| Some((own.name.clone()?, (part, joint))));
            known.joints.extend(own);
        }
        let surfaces = document.surfaces.iter().enumerate();
        let surfaces = surfaces.filter(|(_, surface)| !surface.is_removed);
        known.surfaces = list(surfaces.map(|(at, own)| (at, own.name.clone())), surface_name);
        let materials = document.materials.iter().enumerate();
        known.materials = list(materials.map(|(at, own)| (at, own.name.clone())), material_name);
        let textures = document.textures.iter().enumerate();
        known.textures = list(textures.map(|(at, own)| (at, own.name.clone())), texture_name);
        known
    }

    /// The part and the joint of the model that have the name of a joint of a file.
    pub(super) fn joint(&self, file: &NamedScene, joint: usize) -> Option<(usize, usize)> {
        find(&self.joints, file.names.joints.get(joint)?)
    }

    /// The joint that carries what a joint of a file does: the one of its name, or of the nearest one above it.
    pub(super) fn carrier(&self, file: &NamedScene, joint: usize) -> Option<(usize, usize)> {
        let joints = &file.scene.model.skeleton.joints;
        let above = std::iter::successors(Some(joint), |joint| joints.get(*joint)?.parent);
        above.into_iter().find_map(|joint| self.joint(file, joint))
    }

    pub(super) fn surface(&self, name: &str) -> Option<usize> {
        find(&self.surfaces, name)
    }

    pub(super) fn material(&self, name: &str) -> Option<usize> {
        find(&self.materials, name)
    }

    /// The image that has a name, which can be the one of a file.
    pub(super) fn texture(&self, name: &str) -> Option<usize> {
        let bare = || name.rsplit_once('.').map(|(bare, _)| bare);
        find(&self.textures, name).or_else(|| find(&self.textures, bare()?))
    }
}

fn list(
    things: impl Iterator<Item = (usize, Option<String>)> + Clone,
    usual: fn(usize) -> String,
) -> HashMap<String, usize> {
    let mut names: HashMap<_, _> = things
        .clone()
        .map(|(position, _)| (usual(position), position))
        .collect();
    names.extend(things.filter_map(|(position, name)| Some((name?, position))));
    names
}

/// What has a name, or the name a modelling program has made it from.
fn find<T: Copy>(names: &HashMap<String, T>, name: &str) -> Option<T> {
    names.get(name).or_else(|| names.get(original(name)?)).copied()
}

/// The name that a copy such as `arm.001` comes from.
fn original(name: &str) -> Option<&str> {
    let (original, digits) = name.rsplit_once('.')?;
    let is_copy = digits.len() == COPY_DIGITS && digits.bytes().all(|digit| digit.is_ascii_digit());
    is_copy.then_some(original)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::document::testing::two_parts;

    #[test]
    fn a_joint_is_found_by_its_position_its_name_and_its_copies() {
        let mut document = two_parts();
        Arc::make_mut(&mut document.parts[0]).joints[1].name = Some("hand".to_owned());
        let known = KnownNames::of(&document);
        for name in ["hand", "part0_joint1", "hand.002"] {
            assert_eq!(find(&known.joints, name), Some((0, 1)), "{name}");
        }
        for name in ["hand.02", "", "arm"] {
            assert_eq!(find(&known.joints, name), None, "{name}");
        }
    }

    #[test]
    fn an_image_is_found_by_the_name_of_its_file() {
        let known = KnownNames {
            textures: HashMap::from([("image3".to_owned(), 3)]),
            ..KnownNames::default()
        };
        for name in ["image3", "image3.png", "image3.001"] {
            assert_eq!(known.texture(name), Some(3), "{name}");
        }
        assert_eq!(known.texture("image.png"), None);
    }
}
