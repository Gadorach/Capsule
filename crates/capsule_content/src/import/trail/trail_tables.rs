use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where a version of the game keeps the trails of the weapons.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailTables {
    /// The trails.
    pub trails: Address,
    /// Places on the picture of each way to show them, the first way being without a picture.
    pub pictures: Address,
    /// Colour of all of them, by the position of the colour of the borg.
    pub tints: Address,
    /// Number of the way they are then mixed, in the same order.
    pub tint_blends: Address,
}
