use capsule_model::edit::MovementOwner;
use capsule_modelling::document::{DocumentMovement, ModelDocument};
use capsule_modelling::outline::OutlineNode;

use super::MovementLabel;
use crate::interface::InterfaceTexts;

/// Names what a model is made of.
#[derive(Debug, Clone, Copy)]
pub struct NodeLabels<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The model.
    pub document: &'a ModelDocument,
}

impl NodeLabels<'_> {
    /// The name of something, or what it is and its position.
    pub fn node(&self, node: OutlineNode) -> String {
        let document = self.document;
        let (name, title, position) = match node {
            OutlineNode::Part(part) => (None, "model_part", part),
            OutlineNode::Joint { part, joint } => {
                let named = document.parts.get(part).and_then(|part| part.joints.get(joint));
                (named.and_then(|joint| joint.name.as_ref()), "joint", joint)
            }
            OutlineNode::Surface(surface) => {
                let named = document.surfaces.get(surface);
                (
                    named.and_then(|surface| surface.name.as_ref()),
                    "surface",
                    surface,
                )
            }
            OutlineNode::Material { material, .. } => {
                let named = document.materials.get(material);
                (
                    named.and_then(|material| material.name.as_ref()),
                    "material",
                    material,
                )
            }
            OutlineNode::Texture { texture, .. } => {
                let named = document.textures.get(texture);
                (named.and_then(|texture| texture.name.as_ref()), "image", texture)
            }
        };
        let title = || format!("{} {position}", self.texts.interface(title));
        name.cloned().unwrap_or_else(title)
    }

    /// What a movement is called, with its name and its place in its file.
    pub fn movement(&self, movement: &DocumentMovement) -> MovementLabel {
        let title = |title| MovementLabel {
            title,
            detail: String::new(),
        };
        match (&movement.name, movement.owner) {
            (Some(name), MovementOwner::Body(key)) => {
                let place = format!("{}:{}", key.group, key.index);
                match self.texts.movement(name) {
                    Some(title) => MovementLabel {
                        title,
                        detail: format!("{name} {place}"),
                    },
                    None => MovementLabel {
                        title: name.clone(),
                        detail: place,
                    },
                }
            }
            (Some(name), MovementOwner::Part { .. }) => title(name.clone()),
            (None, MovementOwner::Body(key)) => title(format!("{}:{}", key.group, key.index)),
            (None, MovementOwner::Part { part, index }) => {
                title(format!("{} {part}, {index}", self.texts.interface("model_part")))
            }
        }
    }

    /// What a node is, as a sign.
    pub const fn sign(node: OutlineNode) -> &'static str {
        match node {
            OutlineNode::Part(_) => "\u{25a3}",
            OutlineNode::Joint { .. } => "\u{25c6}",
            OutlineNode::Surface(_) => "\u{25b3}",
            OutlineNode::Material { .. } => "\u{25cf}",
            OutlineNode::Texture { .. } => "\u{25a6}",
        }
    }
}
