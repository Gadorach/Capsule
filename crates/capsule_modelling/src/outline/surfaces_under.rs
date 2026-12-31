use std::collections::BTreeSet;

use super::OutlineNode;
use crate::document::ModelDocument;

/// The surfaces a node has, those of the joints below it included.
#[must_use]
pub fn surfaces_under(document: &ModelDocument, node: OutlineNode) -> BTreeSet<usize> {
    match node {
        OutlineNode::Part(part) => document.surfaces_of(part).map(|(surface, _)| surface).collect(),
        OutlineNode::Joint { part, joint } => {
            let Some(joints) = document.parts.get(part).map(|part| &part.joints) else {
                return BTreeSet::new();
            };
            let is_below = |mut carrier: usize| {
                let mut steps = joints.len();
                while carrier != joint && steps > 0 {
                    let parent = joints.get(carrier).and_then(|carrier| carrier.joint.parent);
                    let Some(parent) = parent else {
                        return false;
                    };
                    (carrier, steps) = (parent, steps - 1);
                }
                carrier == joint
            };
            let surfaces = document.surfaces_of(part);
            surfaces
                .filter(|(_, surface)| is_below(surface.joint))
                .map(|(position, _)| position)
                .collect()
        }
        OutlineNode::Surface(surface)
        | OutlineNode::Material { surface, .. }
        | OutlineNode::Texture { surface, .. } => BTreeSet::from([surface]),
    }
}
