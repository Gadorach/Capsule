use glam::Mat4;
use gltf::json::scene::UnitQuaternion;
use gltf::json::{Extras, Index, Node, Scene, Skin};

use super::{GltfBuilder, NumberUse};
use crate::interchange::SceneExport;
use crate::interchange::scene_export::name_of;
use crate::skeleton::Joint;

impl GltfBuilder {
    /// Adds the joints as the first nodes, in their order, and what binds the surfaces of each piece to them.
    pub(in crate::interchange) fn add_joints(&mut self, export: &SceneExport) {
        let joints = &export.scene.model.skeleton.joints;
        for (position, joint) in joints.iter().enumerate() {
            let children = joints.iter().enumerate();
            let children = children.filter(|(child, _)| !export.left_out.contains(child));
            let children = children.filter(|(_, child)| child.parent == Some(position));
            let children: Vec<_> = children.map(|(child, _)| index(child)).collect();
            self.root.push(Node {
                children: (!children.is_empty()).then_some(children),
                name: name_of(&export.names.joints, position),
                rotation: Some(UnitQuaternion(
                    Joint::rotation(joint.rotation).normalize().to_array(),
                )),
                scale: Some(joint.scale.to_array()),
                translation: Some(joint.translation.to_array()),
                ..Node::default()
            });
        }
        self.places = vec![0; joints.len()];
        let mut nodes = Vec::new();
        for piece in 0..export.scene.pieces.len() {
            let own = joints.iter().enumerate().filter(|(_, joint)| joint.part == piece);
            let own: Vec<_> = own
                .filter(|(joint, _)| !export.left_out.contains(joint))
                .collect();
            for (place, (joint, _)) in (0..).zip(&own) {
                self.places[*joint] = place;
            }
            let roots = own.iter().filter(|(_, joint)| joint.parent.is_none());
            let roots: Vec<_> = roots.map(|(joint, _)| index(*joint)).collect();
            // A node at the top is a piece, so that the roots of one piece need a node above them.
            let top = match roots[..] {
                [root] => root,
                _ => self.root.push(Node {
                    children: (!roots.is_empty()).then_some(roots),
                    name: name_of(&export.names.pieces, piece),
                    ..Node::default()
                }),
            };
            nodes.push(top);
            if own.is_empty() {
                // A skin without joints is not valid.
                self.bind(piece, vec![top], &[Mat4::IDENTITY]);
                continue;
            }
            let (own, inverses): (Vec<_>, Vec<_>) = own
                .into_iter()
                .map(|(position, joint)| (index(position), Mat4::from(joint.inverse_bind)))
                .unzip();
            self.bind(piece, own, &inverses);
        }
        let scene = self.root.push(Scene {
            extensions: None,
            extras: Extras::default(),
            name: None,
            nodes,
        });
        self.root.scene = Some(scene);
    }

    /// Adds what binds the surfaces of a piece to its joints.
    fn bind(&mut self, piece: usize, joints: Vec<Index<Node>>, inverses: &[Mat4]) {
        let rows: Vec<_> = inverses.iter().map(Mat4::to_cols_array).collect();
        let inverses = self.numbers(&rows, NumberUse::Value);
        let skin = self.root.push(Skin {
            extensions: None,
            extras: Extras::default(),
            inverse_bind_matrices: Some(inverses),
            joints,
            name: None,
            skeleton: None,
        });
        debug_assert_eq!(skin.value(), piece, "a skin for each piece");
    }

    /// Adds a node that nothing hangs from at the top of the scene.
    pub(super) fn add_node(&mut self, node: Node) {
        let node = self.root.push(node);
        if let Some(scene) = self.root.scenes.first_mut() {
            scene.nodes.push(node);
        }
    }
}

/// The place of something in the lists of the file.
pub(super) fn index<T>(position: usize) -> Index<T> {
    Index::new(u32::try_from(position).unwrap_or(u32::MAX))
}
