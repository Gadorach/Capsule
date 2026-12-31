use std::collections::BTreeSet;

use super::{OutlineNode, OutlineRow};
use crate::document::ModelDocument;

/// Which branches of the tree of a model are open.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelOutline {
    open: BTreeSet<OutlineNode>,
}

/// The lines of a tree, from its top.
struct RowList<'a> {
    document: &'a ModelDocument,
    outline: &'a ModelOutline,
    is_wanted: &'a dyn Fn(OutlineNode) -> bool,
    /// Whether only what is wanted is shown, with what it is under.
    is_searched: bool,
    rows: Vec<OutlineRow>,
}

impl ModelOutline {
    /// Opens a branch, or closes it.
    pub fn toggle(&mut self, node: OutlineNode) {
        if !self.open.remove(&node) {
            self.open.insert(node);
        }
    }

    /// Opens everything a node is under.
    pub fn reveal(&mut self, document: &ModelDocument, node: OutlineNode) {
        let mut above = parent(document, node);
        while let Some(branch) = above {
            self.open.insert(branch);
            above = parent(document, branch);
        }
    }

    /// The lines of the tree.
    #[must_use]
    pub fn rows(&self, document: &ModelDocument) -> Vec<OutlineRow> {
        self.list(document, &|_| true, false)
    }

    /// The lines that are wanted, with everything they are under.
    #[must_use]
    pub fn found(
        &self,
        document: &ModelDocument,
        is_wanted: &dyn Fn(OutlineNode) -> bool,
    ) -> Vec<OutlineRow> {
        self.list(document, is_wanted, true)
    }

    fn list(
        &self,
        document: &ModelDocument,
        is_wanted: &dyn Fn(OutlineNode) -> bool,
        is_searched: bool,
    ) -> Vec<OutlineRow> {
        let mut list = RowList {
            document,
            outline: self,
            is_wanted,
            is_searched,
            rows: Vec::new(),
        };
        for part in 0..document.parts.len() {
            list.add(OutlineNode::Part(part), 0);
        }
        list.rows
    }
}

impl RowList<'_> {
    /// Adds a node and what is under it, and tells whether anything of it is wanted.
    fn add(&mut self, node: OutlineNode, depth: usize) -> bool {
        let below = children(self.document, node);
        let place = self.rows.len();
        let is_open = self.is_searched || self.outline.open.contains(&node);
        self.rows.push(OutlineRow {
            node,
            depth,
            is_branch: !below.is_empty(),
            is_open,
        });
        let mut is_wanted = (self.is_wanted)(node);
        if is_open {
            for child in below {
                is_wanted |= self.add(child, depth + 1);
            }
        }
        if self.is_searched && !is_wanted {
            self.rows.truncate(place);
        }
        is_wanted
    }
}

/// What is just under a node.
fn children(document: &ModelDocument, node: OutlineNode) -> Vec<OutlineNode> {
    match node {
        OutlineNode::Part(part) => joints_under(document, part, None).collect(),
        OutlineNode::Joint { part, joint } => {
            let surfaces = document.surfaces_of(part);
            let surfaces = surfaces.filter(|(_, surface)| surface.joint == joint);
            let surfaces = surfaces.map(|(surface, _)| OutlineNode::Surface(surface));
            surfaces
                .chain(joints_under(document, part, Some(joint)))
                .collect()
        }
        OutlineNode::Surface(surface) => {
            let material = document.surfaces.get(surface).map(|surface| surface.material);
            let material = material.map(|material| OutlineNode::Material { surface, material });
            material.into_iter().collect()
        }
        OutlineNode::Material { surface, material } => {
            let images = document.images_of(material);
            images
                .map(|(layer, texture)| OutlineNode::Texture {
                    surface,
                    layer,
                    texture,
                })
                .collect()
        }
        OutlineNode::Texture { .. } => Vec::new(),
    }
}

/// The joints of a part that are just under one of them, or the first ones.
fn joints_under(
    document: &ModelDocument,
    part: usize,
    parent: Option<usize>,
) -> impl Iterator<Item = OutlineNode> {
    let joints = document.parts.get(part).into_iter();
    let joints = joints.flat_map(|part| part.joints.iter().enumerate());
    joints
        .filter(move |(_, joint)| joint.joint.parent == parent && !joint.is_removed)
        .map(move |(joint, _)| OutlineNode::Joint { part, joint })
}

/// What a node is just under.
fn parent(document: &ModelDocument, node: OutlineNode) -> Option<OutlineNode> {
    match node {
        OutlineNode::Part(_) => None,
        OutlineNode::Joint { part, joint } => {
            let joint = document.parts.get(part)?.joints.get(joint)?;
            let parent = joint.joint.parent.map(|joint| OutlineNode::Joint { part, joint });
            Some(parent.unwrap_or(OutlineNode::Part(part)))
        }
        OutlineNode::Surface(surface) => {
            let surface = document.surfaces.get(surface)?;
            Some(OutlineNode::Joint {
                part: surface.part,
                joint: surface.joint,
            })
        }
        OutlineNode::Material { surface, .. } => Some(OutlineNode::Surface(surface)),
        OutlineNode::Texture { surface, .. } => {
            let material = document.surfaces.get(surface)?.material;
            Some(OutlineNode::Material { surface, material })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_model::mesh::FaceCulling;
    use capsule_model::skeleton::Joint;
    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::document::{DocumentJoint, DocumentPart, DocumentSurface};

    /// A part whose second joint is under the first one and carries a surface.
    fn document() -> ModelDocument {
        let joint = |parent| DocumentJoint {
            name: None,
            joint: Joint {
                parent,
                part: 0,
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                inverse_bind: Affine3A::IDENTITY,
            },
            is_hidden: false,
            faces_camera: false,
            is_removed: false,
        };
        let removed = DocumentJoint {
            is_removed: true,
            ..joint(Some(0))
        };
        ModelDocument {
            parts: vec![Arc::new(DocumentPart {
                joints: vec![joint(None), joint(Some(0)), removed],
                ..DocumentPart::default()
            })],
            surfaces: vec![Arc::new(DocumentSurface {
                name: None,
                part: 0,
                joint: 1,
                material: 4,
                culling: FaceCulling::Back,
                is_removed: false,
            })],
            ..ModelDocument::default()
        }
    }

    fn nodes(rows: &[OutlineRow]) -> Vec<(OutlineNode, usize)> {
        rows.iter().map(|row| (row.node, row.depth)).collect()
    }

    const FIRST: OutlineNode = OutlineNode::Joint { part: 0, joint: 0 };
    const SECOND: OutlineNode = OutlineNode::Joint { part: 0, joint: 1 };
    const MATERIAL: OutlineNode = OutlineNode::Material {
        surface: 0,
        material: 4,
    };

    #[test]
    fn a_branch_shows_what_is_under_it_once_it_is_open() {
        let document = document();
        let mut outline = ModelOutline::default();
        assert_eq!(nodes(&outline.rows(&document)), [(OutlineNode::Part(0), 0)]);
        outline.toggle(OutlineNode::Part(0));
        let rows = outline.rows(&document);
        assert_eq!(nodes(&rows), [(OutlineNode::Part(0), 0), (FIRST, 1)]);
        assert!(rows[0].is_open && rows[1].is_branch && !rows[1].is_open);
        outline.toggle(OutlineNode::Part(0));
        assert_eq!(outline.rows(&document).len(), 1);
    }

    #[test]
    fn what_is_revealed_is_shown_with_everything_above_it() {
        let document = document();
        let mut outline = ModelOutline::default();
        outline.reveal(&document, MATERIAL);
        let rows = nodes(&outline.rows(&document));
        let expected = [
            (OutlineNode::Part(0), 0),
            (FIRST, 1),
            (SECOND, 2),
            (OutlineNode::Surface(0), 3),
            (MATERIAL, 4),
        ];
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_search_leaves_only_what_is_found_and_what_is_above_it() {
        let document = document();
        let outline = ModelOutline::default();
        let rows = outline.found(&document, &|node| node == SECOND);
        assert_eq!(nodes(&rows), [(OutlineNode::Part(0), 0), (FIRST, 1), (SECOND, 2)]);
        assert!(outline.found(&document, &|_| false).is_empty());
    }
}
