use serde::Serialize;

/// The keys that do something on a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlKeys {
    /// What they do, as the bindings name it.
    pub id: &'static str,
    /// What they do, as the player reads it.
    pub name: String,
    /// When they do it: `battle`, `screens` or `window`.
    pub moment: &'static str,
    /// What is written on them.
    pub keys: Vec<String>,
}
