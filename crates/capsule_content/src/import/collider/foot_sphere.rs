/// Sphere at the feet of a borg, which stands on what carries the borgs.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(in crate::import) struct FootSphere {
    /// Height of the centre above the place of the borg.
    pub(in crate::import) height: f32,
    /// Radius, or 0 when the borg stands on nothing but the stage.
    pub(in crate::import) radius: f32,
}
