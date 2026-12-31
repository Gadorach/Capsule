use capsule_simulation::angle::Heading;

/// What the view of a player changes in what the player asks for.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ViewAim {
    /// Direction the player looks at, which the stick is relative to.
    pub heading: Heading,
    /// Whether the player cannot change the target, which the view is not ready to show.
    pub keeps_target: bool,
}
