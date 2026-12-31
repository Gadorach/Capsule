use serde::Deserialize;

use crate::definition::effect::EffectSpray;

/// Where a spray of an effect comes from.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SprayBinding {
    /// What the disc keeps in no table.
    pub spray: EffectSpray,
    /// Where the limits of its numbers are, when they are in a table.
    #[serde(default)]
    pub ranges: Option<SprayRanges>,
    /// Where the pieces that leave from a place of their own are, if there are some.
    #[serde(default)]
    pub thrown: Option<ThrownRecords>,
    /// Where the speeds that chance chooses the one of each piece from are, if there are some.
    #[serde(default)]
    pub speeds: Option<SpeedRecords>,
}

/// Speeds one after the other in a table.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedRecords {
    /// Name of their table in the region profile.
    pub table: String,
    /// Number of speeds.
    pub count: u32,
    /// What each one is multiplied by.
    #[serde(default = "whole")]
    pub scale: f32,
}

const fn whole() -> f32 {
    1.0
}

/// Pieces with their places, one after the other in a table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrownRecords {
    /// Name of their table in the region profile.
    pub table: String,
    /// Number of pieces.
    pub count: u32,
}

/// The limits of the sizes, the speeds, the distances and the lengths of a spray, in this order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SprayRanges {
    /// Name of their table in the region profile.
    pub table: String,
    /// Their position in it.
    pub record: u32,
}
