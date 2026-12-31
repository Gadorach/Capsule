use thiserror::Error;

/// Why something cannot be done to what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Error)]
#[non_exhaustive]
pub enum OperationRefusal {
    /// It needs something to be selected.
    #[error("nothing is selected")]
    NothingSelected,
    /// It needs faces to be selected.
    #[error("no face is selected")]
    NoFace,
    /// It needs edges to be selected.
    #[error("no edge is selected")]
    NoEdge,
    /// It needs an edge between faces with four sides.
    #[error("the edge is not between faces with four sides")]
    NoRing,
    /// What is selected does not make a face.
    #[error("the selection does not make a new face")]
    NoNewFace,
    /// It needs two lines of edges to be selected.
    #[error("two lines of edges have to be selected")]
    NotTwoLines,
    /// The last thing selected is not a vertex.
    #[error("no vertex is the last selected one")]
    NoActiveVertex,
    /// The first joint of a part stays.
    #[error("the first joint of a part cannot be taken away")]
    FirstJoint,
    /// A joint has to come after the one it follows.
    #[error("the joint cannot follow this one")]
    WrongParent,
    /// No key is chosen.
    #[error("no key is chosen")]
    NoKey,
    /// A file has nothing of what is asked for.
    #[error("the file has none of what is asked for")]
    EmptyFile,
    /// No movement of these joints is played.
    #[error("no movement of these joints is played")]
    NoMovement,
    /// The movement is one of the body, whose file only has what the joints do.
    #[error("the file of this movement only has what the joints do")]
    JointsOnly,
}
