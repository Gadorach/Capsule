use std::collections::HashMap;

use glam::Affine3A;
use ufbx::{Node, Scene};

use super::numbers;

/// Where the nodes were when the surfaces were tied to them, which is where they are at rest.
///
/// The programs can store the nodes in the pose of a movement.
#[derive(Debug, Default)]
pub(super) struct BindPlaces {
    /// The transforms of the nodes from the world, by their numbers in the file.
    places: HashMap<u32, Affine3A>,
}

impl BindPlaces {
    pub(super) fn new(scene: &Scene) -> Self {
        let mut binds = Self::default();
        // What ties a surface to a node is more exact than the pose of the file, which can be an older one.
        for cluster in &scene.skin_clusters {
            if let Some(bone) = &cluster.bone_node {
                binds.add(bone, &cluster.bind_to_world);
            }
        }
        for pose in scene.poses.iter().filter(|pose| pose.is_bind_pose) {
            for bone in &pose.bone_poses {
                if bone.bone_node.bone.is_some() {
                    binds.add(&bone.bone_node, &bone.bone_to_world);
                }
            }
        }
        binds
    }

    /// Where a node was from the world, if the file tells it.
    pub(super) fn of(&self, node: &Node) -> Option<&Affine3A> {
        self.places.get(&node.element.typed_id)
    }

    fn add(&mut self, node: &Node, place: &ufbx::Matrix) {
        let place = numbers::transform(place);
        if place.is_finite() && place.matrix3.determinant() != 0.0 {
            self.places.entry(node.element.typed_id).or_insert(place);
        }
    }
}
