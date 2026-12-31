use super::written_object::WrittenObject;

/// A joint that is already written, as the trees shaped like the joints need it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct WrittenJoint {
    /// Where it is.
    pub(crate) place: usize,
    /// Position of the joint in the piece, or nothing for one that only carries the first ones.
    pub(crate) position: Option<usize>,
    /// The joints that hang from it, by their positions in the list of the written ones.
    pub(crate) children: Vec<usize>,
    /// What it shows.
    pub(crate) objects: Vec<WrittenObject>,
}
