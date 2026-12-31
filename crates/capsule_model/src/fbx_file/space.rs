use std::f32::consts::FRAC_PI_2;

use glam::{Affine3A, Quat, Vec3};
use ufbx::{Node, Scene};

use super::node_place::NodePlace;
use super::numbers;

/// The way from the space the file gives a node to the one a node of the engine has.
///
/// The space of a thing has Y up and the unit of the game, and the one of a bone keeps its axes.
/// The transforms of a file say the same in their own way, where the nodes at the top turn or resize all the others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NodeSpace {
    rotation: Quat,
    scale: f32,
}

/// The spaces of a file.
#[derive(Debug, Clone, Copy)]
pub(super) struct FbxSpaces {
    /// What holds the nodes at the top.
    root: NodeSpace,
    things: NodeSpace,
    bones: NodeSpace,
}

impl NodeSpace {
    /// The transform from the space of the file.
    pub(super) fn transform(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(Vec3::splat(self.scale), self.rotation, Vec3::ZERO)
    }

    /// A translation relative to a node that has this space.
    pub(super) fn translation(&self, translation: Vec3) -> Vec3 {
        self.rotation * translation * self.scale
    }

    /// The turn of a node that has this space, relative to a parent.
    pub(super) fn rotation(&self, parent: &Self, rotation: Quat) -> Quat {
        parent.rotation * rotation * self.rotation.inverse()
    }

    /// The size of a node that has this space, relative to a parent.
    pub(super) fn scale(&self, parent: &Self, scale: Vec3) -> Vec3 {
        // The axes only change places from one space to the other, and the sizes with them.
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| (self.rotation.inverse() * axis).abs());
        Vec3::from_array(axes.map(|axis| axis.dot(scale))) * (parent.scale / self.scale)
    }
}

impl FbxSpaces {
    pub(super) fn new(scene: &Scene) -> Self {
        let root = &scene.root_node.local_transform;
        let root = NodeSpace {
            rotation: numbers::rotation(root.rotation),
            scale: root.scale.x as f32,
        };
        let tops: Vec<&Node> = (scene.root_node.children.iter())
            .map(AsRef::as_ref)
            .filter(|node| node.light.is_none() && node.camera.is_none())
            .collect();
        let scale = own_scale(root.scale, &tops);
        let rotation = own_rotation(root.rotation, &tops);
        Self {
            root,
            things: NodeSpace { rotation, scale },
            bones: NodeSpace {
                rotation: Quat::IDENTITY,
                scale,
            },
        }
    }

    /// The space of a node.
    pub(super) fn of(&self, node: &Node) -> &NodeSpace {
        if node.is_root {
            &self.root
        } else if node.bone.is_some() || node.light.is_some() || node.camera.is_some() {
            &self.bones
        } else {
            &self.things
        }
    }

    /// The space of what holds a node.
    pub(super) fn of_parent(&self, node: &Node) -> &NodeSpace {
        node.parent.as_ref().map_or(&self.root, |parent| self.of(parent))
    }

    /// The place of a node in the spaces of the engine.
    pub(super) fn local(&self, node: &Node, place: &NodePlace) -> NodePlace {
        let (space, parent) = (self.of(node), self.of_parent(node));
        NodePlace {
            translation: parent.translation(place.translation),
            rotation: space.rotation(parent, place.rotation),
            scale: space.scale(parent, place.scale),
        }
    }
}

/// The unit of the space of the things: the one of the file, or the one of the game when the nodes at the top bring it.
fn own_scale(root: f32, tops: &[&Node]) -> f32 {
    let distance = |unit: f32| -> f32 {
        let scales = tops
            .iter()
            .map(|node| numbers::vector(node.local_transform.scale));
        let scales = scales.map(|scale| scale.abs() * (root / unit));
        scales.map(|scale| scale.map(libm::logf).length_squared()).sum()
    };
    if distance(root) <= distance(1.0) {
        root
    } else {
        1.0
    }
}

/// The turn that raises Y in the things, when the nodes at the top have Z up.
fn own_rotation(root: Quat, tops: &[&Node]) -> Quat {
    let rise = |axis: Vec3| -> f32 {
        let things = tops.iter().filter(|node| node.bone.is_none());
        things
            .map(|node| (root * numbers::rotation(node.local_transform.rotation) * axis).y)
            .sum()
    };
    if rise(Vec3::Z) > rise(Vec3::Y) {
        Quat::from_rotation_x(-FRAC_PI_2)
    } else {
        Quat::IDENTITY
    }
}
