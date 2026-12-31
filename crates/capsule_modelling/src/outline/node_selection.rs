use std::collections::BTreeSet;

use super::{OutlineNode, OutlineRow, surfaces_under};
use crate::document::ModelDocument;
use crate::movement::KeyOwner;

/// What the player has chosen in the tree of a model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeSelection {
    nodes: BTreeSet<OutlineNode>,
    active: Option<OutlineNode>,
}

impl NodeSelection {
    /// A single node.
    #[must_use]
    pub fn only(node: OutlineNode) -> Self {
        Self {
            nodes: BTreeSet::from([node]),
            active: Some(node),
        }
    }

    /// The last node that has been chosen.
    #[must_use]
    pub const fn active(&self) -> Option<OutlineNode> {
        self.active
    }

    /// Whether a node is chosen.
    #[must_use]
    pub fn has(&self, node: OutlineNode) -> bool {
        self.nodes.contains(&node)
    }

    /// The nodes.
    pub fn iter(&self) -> impl Iterator<Item = OutlineNode> {
        self.nodes.iter().copied()
    }

    /// Whether nothing is chosen.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Chooses a node with the others, or leaves it when it was the last one chosen.
    pub fn toggle(&mut self, node: OutlineNode) {
        if self.active == Some(node) {
            self.nodes.remove(&node);
            self.active = self.nodes.last().copied();
        } else {
            self.add(node);
        }
    }

    /// Chooses a node with the others.
    pub fn add(&mut self, node: OutlineNode) {
        self.nodes.insert(node);
        self.active = Some(node);
    }

    /// Chooses a node with the others, and those of the same kind between the last one chosen and this one.
    ///
    /// `rows` are the lines of the tree that are shown.
    pub fn reach(&mut self, rows: &[OutlineRow], node: OutlineNode) {
        let place = |wanted: OutlineNode| rows.iter().position(|row| row.node == wanted);
        if let Some((start, end)) = self.active.and_then(place).zip(place(node)) {
            let kind = std::mem::discriminant(&node);
            let between = &rows[start.min(end)..=start.max(end)];
            let between = between.iter().map(|row| row.node);
            let same = between.filter(|own| std::mem::discriminant(own) == kind);
            self.nodes.extend(same);
        }
        self.add(node);
    }

    /// Follows the materials of the surfaces and their images, once they have changed.
    pub(crate) fn settle(&mut self, document: &ModelDocument) {
        let nodes = std::mem::take(&mut self.nodes).into_iter();
        self.nodes = nodes.map(|node| node.settled(document)).collect();
        self.active = self.active.map(|node| node.settled(document));
    }

    /// The surfaces of what is chosen.
    #[must_use]
    pub fn surfaces(&self, document: &ModelDocument) -> BTreeSet<usize> {
        self.iter()
            .flat_map(|node| surfaces_under(document, node))
            .collect()
    }

    /// The parts of what is chosen.
    #[must_use]
    pub fn parts(&self, document: &ModelDocument) -> BTreeSet<usize> {
        self.iter().filter_map(|node| node.part(document)).collect()
    }

    /// The joints that are chosen, by their parts and by their positions in them.
    pub fn joints(&self) -> impl Iterator<Item = (usize, usize)> {
        self.iter().filter_map(|node| match node {
            OutlineNode::Joint { part, joint } => Some((part, joint)),
            OutlineNode::Part(_)
            | OutlineNode::Surface(_)
            | OutlineNode::Material { .. }
            | OutlineNode::Texture { .. } => None,
        })
    }

    /// What is chosen that a movement of a part can change: its joints, and the materials of its surfaces.
    #[must_use]
    pub fn key_owners(&self, document: &ModelDocument, part: usize) -> BTreeSet<KeyOwner> {
        let owners = self.iter().filter_map(|node| node.key_owner(document, part));
        owners.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::testing::two_parts;

    #[test]
    fn a_node_leaves_when_it_is_chosen_again() {
        let [first, second] = [OutlineNode::Surface(1), OutlineNode::Surface(4)];
        let mut nodes = NodeSelection::only(first);
        nodes.toggle(second);
        assert_eq!(nodes.active(), Some(second));
        // The first one was not the last one chosen: it becomes so.
        nodes.toggle(first);
        assert_eq!((nodes.active(), nodes.iter().count()), (Some(first), 2));
        nodes.toggle(first);
        assert_eq!(nodes, NodeSelection::only(second));
        nodes.toggle(second);
        assert!(nodes.is_empty());
        assert_eq!(nodes.active(), None);
    }

    #[test]
    fn a_node_is_chosen_with_those_up_to_it() {
        let row = |node| OutlineRow {
            node,
            depth: 0,
            is_branch: false,
            is_open: false,
        };
        let surface = OutlineNode::Surface(1);
        let [first, second, third] = [0, 1, 2].map(OutlineNode::Part);
        let rows = [first, surface, second, third].map(row);
        let mut nodes = NodeSelection::only(surface);
        nodes.reach(&rows, third);
        assert_eq!(nodes.iter().collect::<Vec<_>>(), [second, third, surface]);
        assert_eq!(nodes.active(), Some(third));
        nodes.reach(&rows, first);
        assert_eq!(nodes.iter().count(), 4);
        // What is not shown is not reached from.
        let mut nodes = NodeSelection::only(OutlineNode::Part(7));
        nodes.reach(&rows, second);
        assert_eq!(nodes.iter().collect::<Vec<_>>(), [second, OutlineNode::Part(7)]);
        let document = two_parts();
        let mut nodes = NodeSelection::only(OutlineNode::Surface(2));
        nodes.add(OutlineNode::Joint { part: 0, joint: 1 });
        nodes.add(OutlineNode::Surface(9));
        assert_eq!(nodes.parts(&document), [0, 1].into());
    }

    #[test]
    fn only_joints_are_joints() {
        let mut nodes = NodeSelection::only(OutlineNode::Joint { part: 1, joint: 3 });
        nodes.add(OutlineNode::Surface(2));
        assert_eq!(nodes.joints().collect::<Vec<_>>(), [(1, 3)]);
    }

    #[test]
    fn a_movement_changes_what_is_chosen_in_its_part() {
        let document = two_parts();
        let surface = 2;
        let own = document.surfaces[surface].material;
        let mut nodes = NodeSelection::only(OutlineNode::Joint { part: 0, joint: 1 });
        nodes.add(OutlineNode::Joint { part: 1, joint: 0 });
        nodes.add(OutlineNode::Surface(0));
        nodes.add(OutlineNode::Texture {
            surface,
            layer: 0,
            texture: 0,
        });
        let owners = |part| nodes.key_owners(&document, part).into_iter().collect::<Vec<_>>();
        assert_eq!(owners(0), [KeyOwner::Joint(1)]);
        assert_eq!(owners(1), [KeyOwner::Joint(0), KeyOwner::Material(own)]);
    }
}
