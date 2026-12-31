use fbxcel::tree::v7400::NodeId;
use glam::{Affine3A, Vec3};

use super::fbx_builder::SCENE;
use super::{FbxBuilder, FbxObject, PropertyValue};
use crate::interchange::SceneExport;
use crate::interchange::scene_export::name_of;
use crate::skeleton::Joint;

const NODE_VERSION: i32 = 232;
const POSE_VERSION: i32 = 100;
/// The way the sizes of the parents apply to a node, which is the one of the game.
const PARENT_FIRST: i32 = 1;
/// How large the joints are drawn, in centimetres.
const JOINT_SIZE: f64 = 5.0;

impl FbxBuilder {
    /// Adds the joints that are written, under a node for each piece that does not have a single root.
    pub(in crate::interchange) fn add_joints(&mut self, export: &SceneExport) {
        let joints = &export.scene.model.skeleton.joints;
        self.joints = vec![None; joints.len()];
        for piece in 0..export.scene.pieces.len() {
            let own = joints.iter().enumerate();
            let own = own.filter(|(at, joint)| joint.part == piece && !export.left_out.contains(at));
            let roots = own.clone().filter(|(_, joint)| joint.parent.is_none());
            // A node at the top is a piece, so that the roots of one piece need a node above them.
            let top = if roots.count() == 1 {
                SCENE
            } else {
                let name = name_of(&export.names.pieces, piece);
                self.add_piece(&name.unwrap_or_else(|| format!("part{piece}")))
            };
            for (position, joint) in own {
                let number = self.add_joint(name_of(&export.names.joints, position), position, joint);
                self.joints[position] = Some(number);
                if joint.parent.is_none() {
                    self.connect(number, top);
                }
            }
        }
        for (position, joint) in joints.iter().enumerate() {
            let parent = joint
                .parent
                .and_then(|parent| self.joints.get(parent).copied().flatten());
            if let (Some(number), Some(parent)) = (self.joints[position], parent) {
                self.connect(number, parent);
            }
        }
    }

    fn add_joint(&mut self, name: Option<String>, position: usize, joint: &Joint) -> i64 {
        let name = name.unwrap_or_else(|| format!("joint{position}"));
        let node = self.add_node(&name, "LimbNode", joint);
        let bone = self.object(["NodeAttribute", "NodeAttribute"], &name, "LimbNode");
        self.properties(bone.node, [("Size", PropertyValue::Double(JOINT_SIZE))]);
        self.add(bone.node, "TypeFlags", "Skeleton");
        self.connect(bone.number, node.number);
        node.number
    }

    /// Adds a node that holds the roots of a piece.
    fn add_piece(&mut self, name: &str) -> i64 {
        let rest = Joint {
            parent: None,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let node = self.add_node(name, "Null", &rest);
        let mark = self.object(["NodeAttribute", "NodeAttribute"], name, "Null");
        self.add(mark.node, "TypeFlags", "Null");
        self.connect(mark.number, node.number);
        self.connect(node.number, SCENE);
        node.number
    }

    /// Adds a node that has the place of a joint.
    pub(super) fn add_node(&mut self, name: &str, role: &str, joint: &Joint) -> FbxObject {
        let node = self.object(["Model", "Model"], name, role);
        self.add(node.node, "Version", NODE_VERSION);
        let rotation = joint.rotation.map(f32::to_degrees);
        self.properties(
            node.node,
            [
                ("InheritType", PropertyValue::Choice(PARENT_FIRST)),
                ("DefaultAttributeIndex", PropertyValue::Integer(0)),
                (
                    PropertyValue::TRANSLATION,
                    PropertyValue::Translation(joint.translation),
                ),
                (PropertyValue::ROTATION, PropertyValue::Rotation(rotation)),
                (PropertyValue::SCALE, PropertyValue::Scale(joint.scale)),
            ],
        );
        self.add(node.node, "Culling", "CullingOff");
        node
    }

    /// Adds where the joints and the surfaces are as they are bound.
    pub(super) fn add_pose(&mut self, export: &SceneExport, surfaces: &[i64]) {
        let pose = self.object(["Pose", "Pose"], "rest", "BindPose");
        self.add(pose.node, "Type", "BindPose");
        self.add(pose.node, "Version", POSE_VERSION);
        let joints = export.scene.model.skeleton.joints.iter().zip(self.joints.clone());
        let joints = joints.filter_map(|(joint, number)| Some((number?, bound(joint))));
        let surfaces = surfaces.iter().map(|surface| (*surface, Affine3A::IDENTITY));
        let places: Vec<_> = surfaces.chain(joints).collect();
        self.add(
            pose.node,
            "NbPoseNodes",
            i32::try_from(places.len()).unwrap_or(i32::MAX),
        );
        for (number, place) in places {
            let node = self.node(pose.node, "PoseNode", []);
            self.add(node, "Node", number);
            self.add_matrix(node, "Matrix", place);
        }
    }

    /// Adds a transform under a node.
    pub(super) fn add_matrix(&mut self, parent: NodeId, name: &str, matrix: Affine3A) {
        let numbers = glam::Mat4::from(matrix).to_cols_array();
        self.add(parent, name, numbers.map(f64::from).to_vec());
    }
}

/// Where a joint is in the scene as the surfaces are bound to it.
pub(super) fn bound(joint: &Joint) -> Affine3A {
    // A joint without any size cannot be turned back, and nothing of it is seen.
    let is_flat = joint.inverse_bind.matrix3.determinant() == 0.0 || !joint.inverse_bind.is_finite();
    if is_flat {
        Affine3A::IDENTITY
    } else {
        joint.inverse_bind.inverse()
    }
}
