use serde::Deserialize;

/// How the keys of the movements tilt the stick.
///
/// A key tilts it a little, then all the way, so that it only moves the unit.
/// The second of two quick presses pushes it all the way at once, which starts the quick moves.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyTilt {
    /// Tilt a key starts with, from 0 to 1.
    pub first: f32,
    /// Seconds it stays there.
    pub seconds: f32,
    /// Longest time between two presses of a key for the second one to push the stick, in seconds.
    pub push_seconds: f32,
}
