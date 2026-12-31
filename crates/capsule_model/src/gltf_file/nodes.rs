use std::collections::HashMap;

use glam::{Quat, Vec3};
use gltf::khr_lights_punctual::Kind;
use gltf::{Document, Node};

use super::GltfReader;
use crate::exchange::{ExchangeLight, ExchangeNode};

/// The nodes of the shown scene, each one followed by all that hangs from it.
#[derive(Default)]
pub(super) struct GltfNodes {
    pub(super) nodes: Vec<ExchangeNode>,
    /// Position of each node of the file among them.
    positions: HashMap<usize, usize>,
}

impl GltfNodes {
    pub(super) fn new(document: &Document) -> Self {
        let mut nodes = Self::default();
        let scene = document.default_scene().or_else(|| document.scenes().next());
        for root in scene.iter().flat_map(|scene| scene.nodes()) {
            nodes.add(&root, None);
        }
        nodes
    }

    /// Position of a node, if the scene shows it.
    pub(super) fn position(&self, node: &Node) -> Option<usize> {
        self.positions.get(&node.index()).copied()
    }

    fn add(&mut self, node: &Node, parent: Option<usize>) {
        // Only a damaged file has a node at two places, which could even hang from itself.
        if self.positions.contains_key(&node.index()) {
            return;
        }
        let (translation, rotation, scale) = node.transform().decomposed();
        let position = self.nodes.len();
        self.nodes.push(ExchangeNode {
            name: node.name().map(str::to_owned),
            parent,
            translation: Vec3::from(translation),
            rotation: Quat::from_array(rotation),
            scale: Vec3::from(scale),
            is_holder: node.camera().is_some() || node.light().is_some() || node.skin().is_some(),
        });
        self.positions.insert(node.index(), position);
        for child in node.children() {
            self.add(&child, Some(position));
        }
    }
}

impl GltfReader {
    /// The lights that shine from infinitely far away, along -Z.
    pub(super) fn lights(&self) -> Vec<ExchangeLight> {
        let lights = self.document.nodes().filter_map(|node| {
            let light = node.light()?;
            let node = self.nodes.position(&node)?;
            matches!(light.kind(), Kind::Directional).then(|| ExchangeLight {
                node,
                direction: Vec3::NEG_Z,
                colour: Vec3::from(light.color()),
                intensity: light.intensity(),
            })
        });
        lights.collect()
    }
}
