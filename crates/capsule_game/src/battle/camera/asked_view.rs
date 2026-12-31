use capsule_simulation::unit::UnitId;

/// What the plan of a battle asks a camera to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AskedView {
    /// The unit.
    pub unit: UnitId,
    /// Its joint the camera looks at.
    pub joint: usize,
    /// Distance the camera comes to.
    pub distance: f32,
    /// Ticks the camera stays there.
    pub ticks: u32,
    /// Whether the battle stands still meanwhile.
    pub stops: bool,
}
