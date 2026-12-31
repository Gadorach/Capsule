use crate::operation::building::Extrude;
use crate::operation::cutting::LoopCut;

/// What a gesture of the mouse does to what is selected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GestureEffect {
    /// It moves, turns or resizes it.
    Transform,
    /// It pulls it.
    Extrude(Extrude),
    /// It moves a copy of it.
    Duplicate,
    /// It adds a border inside the faces.
    Inset {
        /// Whether each face has its own.
        is_each_face: bool,
    },
    /// It moves the cut of a ring of faces along its edges.
    Slide(LoopCut),
}
