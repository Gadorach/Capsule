use capsule_content::definition::borg::BorgCamera;
use capsule_simulation::angle::Heading;
use glam::Vec3;

/// A unit a camera that goes around by itself can show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RovingSubject {
    /// Where the feet of the unit are.
    pub position: Vec3,
    /// Middle of its body.
    pub centre: Vec3,
    /// Direction it looks at.
    pub facing: Heading,
    /// Height of its body.
    pub height: f32,
    /// Where the usual camera stays around its borg.
    pub camera: BorgCamera,
    /// How much its size changes the height the camera looks at.
    pub size: f32,
    /// Position among the units of the one it aims at, and place it aims at.
    pub target: Option<(usize, Vec3)>,
    /// Whether it is there.
    pub is_there: bool,
    /// Whether it does what it wants, instead of coming or of being a part of another one.
    pub is_free: bool,
    /// Whether something hits it or it lies on the ground.
    pub is_hurt: bool,
}
