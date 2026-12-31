/// Where the selected vertices go when they become one.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum MergeKind {
    /// Their middle.
    Centre,
    /// The last one that has been selected.
    Last,
    /// The middle of each group that edges link.
    Each,
    /// The first of those that are closer to one another than a distance.
    Distance(f32),
}
