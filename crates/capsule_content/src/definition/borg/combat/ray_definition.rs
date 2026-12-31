use serde::{Deserialize, Serialize};

use super::RaySweep;

/// How a projectile stays on its unit and strikes everything along a line.
///
/// It lasts as long as the unit goes on playing what it played when it shot.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RayDefinition {
    /// Distance it reaches, or nothing for the longest distance of the shots of the borg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<f32>,
    /// What the distance of its target is multiplied by to give the distance it reaches instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_share: Option<f32>,
    /// Whether that share is one of the distance it would reach without any target instead.
    #[serde(default)]
    pub shares_length: bool,
    /// Ticks it follows its target for, or nothing to follow it until the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_ticks: Option<u32>,
    /// How it goes over its target, or nothing to go straight to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sweep: Option<RaySweep>,
    /// Ticks it takes to reach its full width.
    #[serde(default)]
    pub growth_ticks: u32,
    /// Ticks its width would take to grow at its first pace, and to shrink once the unit lets it go.
    /// Each tick adds or takes the share of one of the ticks that are left, and it only strikes at its full width.
    #[serde(default)]
    pub swell_ticks: u32,
    /// Ticks it takes to reach its whole distance.
    #[serde(default)]
    pub reach_ticks: u32,
    /// Ticks it still strikes for once the unit has let it go.
    #[serde(default)]
    pub release_ticks: u32,
    /// Whether it stays where it is for those ticks, which are the last ones it lasts too.
    #[serde(default)]
    pub rests_when_released: bool,
    /// Ticks it takes to disappear.
    #[serde(default)]
    pub fading_ticks: u32,
    /// Whether it still strikes while it disappears, unless the unit ends its attack.
    #[serde(default)]
    pub strikes_when_fading: bool,
    /// Whether it can hit a unit again in every tick of its own unit.
    #[serde(default)]
    pub repeats: bool,
}
