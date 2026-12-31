use super::OutlineNode;

/// A line of the tree of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutlineRow {
    /// What it shows.
    pub node: OutlineNode,
    /// How many others it is under.
    pub depth: usize,
    /// Whether it has others under it.
    pub is_branch: bool,
    /// Whether those are shown.
    pub is_open: bool,
}
