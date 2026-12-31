use serde::Deserialize;

/// Which borgs stand on their feet.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeetBinding {
    /// Numbers of the ways to move of these borgs.
    pub stances: Vec<u8>,
    /// Families whose borgs come down on their place all the same.
    pub landing_on_place: Vec<u32>,
    /// Joint of the hips.
    pub hip_joint: usize,
}

impl FeetBinding {
    /// Whether the borgs that move in a way stand on their feet.
    pub(super) fn applies_to(&self, stance: u8) -> bool {
        self.stances.contains(&stance)
    }

    /// Whether those of a family come down on them.
    pub(super) fn lands(&self, family: u32) -> bool {
        !self.landing_on_place.contains(&family)
    }
}
