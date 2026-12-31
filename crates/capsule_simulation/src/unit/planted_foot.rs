use capsule_model::skeleton::Limb;
use glam::Vec3;

/// A foot that the ground holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlantedFoot {
    /// The leg it ends.
    pub(super) leg: Limb,
    /// Where its joint goes.
    pub(super) place: Vec3,
    /// How much higher that is than where the clip puts it.
    pub(super) rise: f32,
    /// Direction it stands up to, unless it only turns as its clip wants.
    pub(super) up: Option<Vec3>,
}
