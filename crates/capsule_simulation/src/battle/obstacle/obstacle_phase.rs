/// What an obstacle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObstaclePhase {
    /// It stands at its place.
    Standing,
    /// It is not there any more.
    Broken {
        /// Ticks before it starts to come back, or nothing when it never does.
        ticks_left: Option<u32>,
    },
    /// It comes back from under the floor.
    Rising {
        /// Ticks since it has started to.
        ticks: u32,
    },
    /// It goes back under the floor.
    Sinking {
        /// Ticks since it has started to.
        ticks: u32,
    },
    /// It is under the floor until it comes again with its group.
    Away,
}
