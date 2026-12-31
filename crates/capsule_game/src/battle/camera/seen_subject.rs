use capsule_content::definition::borg::{BorgCamera, EndView};
use capsule_simulation::angle::Heading;
use glam::Vec3;

/// A unit shown by a camera that does not follow it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeenSubject {
    /// The point of the unit the camera turns to.
    pub point: Vec3,
    /// Place of the unit.
    pub position: Vec3,
    /// Direction the unit looks at.
    pub facing: Heading,
    /// Its size at this moment, 1 being the one of its model.
    pub size: f32,
    /// How a camera follows its borg, whatever its size.
    pub camera: BorgCamera,
    /// What multiplies the heights the camera looks at, the smallest views looking higher.
    pub height_share: f32,
    /// How its borg is shown once the battle is over.
    pub end: EndView,
}
