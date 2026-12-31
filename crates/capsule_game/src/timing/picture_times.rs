use std::time::Duration;

/// How long the parts of a picture took.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PictureTimes {
    /// Time since the previous picture was shown.
    pub interval: Duration,
    /// Difference between that time and the one the game went on by, which is what makes a movement uneven.
    pub uneven: Duration,
    /// Time from the moment the picture was begun to the moment it was ready.
    pub whole: Duration,
    /// Part of it spent in the ticks of the game.
    pub ticks: Duration,
    /// Part of it spent in the orders of the drawing.
    pub drawing: Duration,
}
