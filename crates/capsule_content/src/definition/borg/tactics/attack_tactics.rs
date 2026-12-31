use serde::{Deserialize, Serialize};

use super::AttackOdds;

/// When and how the machine uses an attack.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackTactics {
    /// What the attack is.
    pub kind: AttackKind,
    /// Who it is for.
    #[serde(default)]
    pub aim: AttackAim,
    /// How the button is used.
    #[serde(default)]
    pub press: AttackPress,
    /// Longest distance the machine shoots from, the strikes having the ranges of the borg.
    #[serde(default)]
    pub reach: f32,
    /// Chances that it is chosen.
    #[serde(default)]
    pub odds: AttackOdds,
}

/// What an attack is for the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackKind {
    /// It reaches a unit that is near.
    Strike,
    /// It reaches a unit that is far.
    Shot,
}

/// Who an attack is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackAim {
    /// The other teams.
    #[default]
    Enemy,
    /// The units of the same team that have lost hit points.
    HurtAlly,
    /// The units of the same team.
    Ally,
}

/// How the button of an attack is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackPress {
    /// Until the attack starts.
    #[default]
    Once,
    /// Again and again as long as the attack lasts.
    Repeated,
    /// Held until the attack is ready, then until its target can be reached.
    Charged,
    /// Held until the attack is ready.
    ChargedAtOnce,
}
