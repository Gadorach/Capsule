/// What the controllers do in the hands of the players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RumbleOrder {
    /// A controller follows a pattern from its start.
    Start {
        /// Position of the controller.
        port: usize,
        /// Number of the pattern.
        pattern: usize,
    },
    /// The player of a controller wants it to vibrate from now on, or not.
    Allow {
        /// Position of the controller.
        port: usize,
        /// Whether it vibrates.
        is_allowed: bool,
    },
    /// Every controller stops.
    Stop,
}
