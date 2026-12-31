/// What a projectile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ProjectilePhase {
    /// It flies, and strikes what it meets.
    Flying,
    /// It has met something, and what follows its tip arrives.
    Arriving,
    /// It goes on without striking anything, thinner and thinner.
    Fading,
    /// Nothing is left of it.
    Gone,
}
