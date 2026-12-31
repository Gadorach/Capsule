use glam::Vec3;

/// How a hit comes, which decides whether what only guards one side stops it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Approach {
    /// It stays where it is.
    Standing {
        /// Its centre.
        place: Vec3,
        /// Where the unit that strikes is, or the same place for a projectile.
        holder: Vec3,
    },
    /// Something round goes from a place to another.
    Going {
        /// Where it comes from.
        start: Vec3,
        /// Its radius.
        radius: f32,
    },
    /// Something long goes some way.
    Sweeping(Vec3),
}
