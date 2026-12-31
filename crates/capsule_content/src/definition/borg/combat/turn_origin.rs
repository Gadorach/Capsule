use serde::{Deserialize, Serialize};

/// What the turn of a joint to a target is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOrigin {
    /// Where the joint points, its third axis being its muzzle.
    #[default]
    Muzzle,
    /// The front of its unit, whatever the joint points at itself.
    Body,
    /// The direction its holder points at, whatever the joint points at itself.
    Holder,
    /// The height the joint points at along its axis that points ahead, seen from its holder: it only tilts.
    Arm,
    /// The ground, as if the joint was level, seen from its holder: it only tilts.
    Ground,
}
