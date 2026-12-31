use serde::Deserialize;

/// Something a script asks of the program of its borg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ScriptCall {
    /// What it asks for.
    pub number: u8,
    /// Number that goes with it.
    pub value: u8,
}
