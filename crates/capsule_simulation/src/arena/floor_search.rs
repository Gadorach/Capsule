use glam::Vec3;

/// What a body, or one of its feet, looks for the floor under it with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FloorSearch {
    /// Where it is.
    pub(crate) place: Vec3,
    /// How far above its place a floor still holds it.
    pub(crate) reach: f32,
    /// Height of the feet of the body a tick ago, which the ceiling is looked for from.
    pub(crate) feet: f32,
    /// How far the feet of the body have come down since then, through floors that hold it all the same.
    pub(crate) descent: f32,
}
