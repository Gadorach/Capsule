use serde::Serialize;

use super::ControlKeys;

/// Something the player holds, and what its keys do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceSheet {
    /// What the orders call it.
    pub id: String,
    /// What the player calls it.
    pub name: String,
    /// Whether it is the one used last.
    pub is_used: bool,
    /// What its keys do.
    pub controls: Vec<ControlKeys>,
}
