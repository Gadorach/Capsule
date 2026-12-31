use capsule_modelling::outline::OutlineNode;

use crate::model_editor::opened::OpenedModel;

/// What the commands of a menu are done to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuSubject {
    /// Whether the player works on the geometry of a part.
    pub is_shaping: bool,
    /// Whether the joints can be given keys, which is so unless only materials are selected.
    pub has_joints: bool,
    /// Whether materials are selected.
    pub has_materials: bool,
}

impl MenuSubject {
    /// What the player works on and has selected.
    pub fn of(opened: &OpenedModel) -> Self {
        let nodes = &opened.session.state().nodes;
        let is_material =
            |node: OutlineNode| matches!(node, OutlineNode::Material { .. } | OutlineNode::Texture { .. });
        let has_materials = nodes.iter().any(is_material);
        Self {
            is_shaping: opened.is_shaping(),
            has_joints: !has_materials || nodes.joints().next().is_some(),
            has_materials,
        }
    }
}
