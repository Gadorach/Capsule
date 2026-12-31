use serde::{Deserialize, Serialize};

/// A turn that chance shares between two axes, and that goes either way around each of them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedSpin {
    /// The turn of a tick, in degrees.
    pub turn: f32,
    /// The axes, X being 0.
    pub axes: [usize; 2],
}
