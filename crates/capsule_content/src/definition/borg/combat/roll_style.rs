use serde::{Deserialize, Serialize};

/// How a borg that lies on the ground goes where it is asked to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollStyle {
    /// It rolls to one of its four sides, again and again.
    #[default]
    Repeated,
    /// It slides there without turning, for as long as it is asked to.
    Drifting,
    /// It gets up while it turns to one of its sides.
    Turning,
    /// It gets up while it turns to the very direction it is asked to go.
    Facing,
    /// It faces the other way first, and gets up while it turns to one of its sides.
    Reversed,
}
