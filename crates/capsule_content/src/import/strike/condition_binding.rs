use serde::Deserialize;

use super::{ConditionReceiver, FlagWord};
use crate::import::BorgKind;

/// Level of the conditions whose binding has none.
const USUAL_LEVEL: i32 = 1;

/// What a flag of the strikes gives to what they hit.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionBinding {
    /// Name of the condition.
    pub gives: String,
    /// Where the flag is.
    pub word: FlagWord,
    /// The flag.
    pub flag: u16,
    /// Who receives it.
    #[serde(default)]
    pub to: ConditionReceiver,
    /// Level of the condition.
    #[serde(default = "usual_level")]
    pub level: i32,
    /// Whether that level is multiplied by a number of the strike.
    #[serde(default)]
    pub is_scaled: bool,
    /// Whether the strike does nothing else.
    #[serde(default)]
    pub only_touches: bool,
    /// Borgs that withstand it whatever their flags are.
    #[serde(default)]
    pub ignored_by: Vec<BorgKind>,
}

const fn usual_level() -> i32 {
    USUAL_LEVEL
}
