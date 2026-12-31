use serde::{Deserialize, Serialize};

/// How a piece of an effect goes around the centre of it, along the axes of the stage.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PieceOrbit {
    /// Where it is from the centre before any turn, for a unit of the usual size.
    pub offset: [f32; 3],
    /// Angle around the Y axis it starts at, in degrees.
    pub start: f32,
    /// How much it turns in each tick, in degrees.
    pub turn: f32,
    /// How far it goes up and down.
    pub rise: f32,
    /// How much each tick adds to the angle whose sine tells how far up it is, which starts like the other one.
    pub rise_turn: f32,
}
