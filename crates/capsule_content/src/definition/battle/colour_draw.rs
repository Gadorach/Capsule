use serde::{Deserialize, Serialize};

/// Colours that some of the units that come during a battle have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourDraw {
    /// Colours one of which is drawn, a colour that is there twice having twice as many chances.
    ///
    /// A borg that does not have the drawn colour keeps its usual one.
    pub colours: Vec<String>,
    /// Number of units among which one has a drawn colour.
    pub one_in: u32,
}
