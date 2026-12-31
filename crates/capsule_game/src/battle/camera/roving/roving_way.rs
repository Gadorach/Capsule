use capsule_simulation::angle::Heading;
use glam::Vec3;

/// How a camera that goes around by itself moves during a shot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum RovingWay {
    /// It stays at a place, looking at the middle of the body.
    Still {
        /// Its place.
        eye: Vec3,
    },
    /// It keeps up with the unit while it comes nearer.
    Approach {
        /// Way from the place it looks at.
        offset: Vec3,
        /// What a tick adds to that way.
        step: Vec3,
    },
    /// It goes over the floor whatever the unit does.
    Travel {
        /// Its place.
        eye: Vec3,
        /// What a tick adds to that place.
        step: Vec3,
    },
    /// It turns with the unit.
    Beside {
        /// Turn from the way the unit faces.
        side: Heading,
        /// Distance from the place it looks at.
        distance: f32,
    },
    /// It looks from above.
    Drift {
        /// Its place.
        eye: Vec3,
        /// What a tick adds to that place.
        step: Vec3,
    },
}
