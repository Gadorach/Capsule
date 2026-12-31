use serde::Deserialize;

use super::{CallSound, ScriptCall};

/// Something a script asks of the program of its borg, and what is heard then.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HeardCall {
    /// What it asks for.
    #[serde(flatten)]
    pub call: ScriptCall,
    /// What is heard then.
    #[serde(flatten)]
    pub sound: CallSound,
}
