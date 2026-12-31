use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{PushOrigin, ReactionDefinition, ShotChange};
use crate::definition::audio::SoundName;
use crate::definition::rumble::StrikeRumble;

/// What a hit does.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StrikeDefinition {
    /// Hit points taken.
    pub damage: f32,
    /// Poise taken; the victim is interrupted when it has none left.
    pub stagger: f32,
    /// Balance taken; the victim falls when it has none left.
    pub imbalance: f32,
    /// Share of a further hit that counts in the resistance to long combos, in hundredths.
    pub combo: f32,
    /// Ticks both sides stay still.
    pub freeze_ticks: u32,
    /// Whether the unit it hits goes on as if nothing had touched it: it neither stops nor flashes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_unfelt: bool,
    /// Whether its hits count as received by chance, whatever it is aimed at, and not at all for the unit that strikes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_incidental: bool,
    /// What the victim does when it is interrupted.
    pub reaction: ReactionDefinition,
    /// Strength of the push, as a line of the tables of the rules.
    pub push: usize,
    /// What decides the direction of the push.
    pub push_origin: PushOrigin,
    /// Angle added to that direction, in degrees.
    pub push_turn: f32,
    /// Angle added to how far up that direction goes, in degrees.
    pub push_rise: f32,
    /// Ticks from a time the swing strikes to the next one, whether it has hit something or not, or nothing for once.
    ///
    /// Each of its volumes counts them for itself, and hits the same victims again each time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_ticks: Option<u32>,
    /// Whether it hits everyone in its way, or only the nearest.
    pub pierces: bool,
    /// Whether it goes through allies.
    pub spares_allies: bool,
    /// Whether it also hits the unit it comes from, unless what carries it spares that unit.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reaches_owner: bool,
    /// Whether it hits an ally that bursts.
    pub reaches_bursting_allies: bool,
    /// Whether it also hits the decorations of the stage, which feel nothing.
    pub reaches_decor: bool,
    /// Whether it gives hit points instead of taking them.
    pub heals: bool,
    /// What it changes in the shots that go through what carries it, which nothing else can touch.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alters_shots: Vec<ShotChange>,
    /// Sparks it makes, as a line of those of the rules, if it makes any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spark: Option<usize>,
    /// Sounds it makes in turn, for each size of the victim from the smallest one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Vec<SoundName>>,
    /// How strongly the player who receives it feels it.
    #[serde(skip_serializing_if = "StrikeRumble::is_usual")]
    pub rumble: StrikeRumble,
    /// Whether the allies take as much from it as the others.
    pub is_ruthless: bool,
    /// Whether it does as much at the end of a long combo as at its start.
    pub ignores_combo: bool,
    /// Curve of its damage by share of its hit points the attacker has lost.
    pub health_curve: usize,
    /// Curve of its damage by share of its energy the team of the attacker has lost.
    pub energy_curve: usize,
    /// Levels of the conditions it gives, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub gives: BTreeMap<String, i32>,
    /// Levels of the conditions it gives to the unit that strikes, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub earns: BTreeMap<String, i32>,
    /// Whether it gives them without hitting.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_touches: bool,
}
