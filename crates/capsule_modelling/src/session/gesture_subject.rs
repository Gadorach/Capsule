/// What a gesture is done to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GestureSubject {
    /// The geometry that is selected.
    Geometry,
    /// Whole surfaces.
    Surfaces,
    /// The joints that are selected.
    Joints,
}
