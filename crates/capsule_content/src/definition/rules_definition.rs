use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::action::Assignments;
use super::audio::BattleSoundRules;
use super::borg::LevelGrowth;
use super::borg::combat::ShotChange;
use super::common::DefinitionId;
use super::condition::{ConditionDefinition, ConditionLevels};
use super::damage::DamageDefinition;
use super::effect::BattleEffectRules;
use super::obstacle::ObstacleRules;
use super::shadow::ShadowRules;
use super::trail::TrailRules;
use super::{
    BurstDefinition, ExchangeDefinition, ForceDefinition, FusionRules, GroundTiltDefinition, JointRules,
    LandingDefinition, PlantingRules, RuleTransition, ShotChangeDefinition, StickPushDefinition,
    TimeStopRules, WedgeDefinition,
};

/// The rules of a battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RulesDefinition {
    /// Steps of the simulation in a second.
    pub tick_rate: u32,
    /// Role of the action a unit starts with.
    pub first_action: String,
    /// Number of directions the stick is rounded to, or 0 for none.
    pub stick_directions: u32,
    /// Tilt of the stick under which it counts as released, from 0 to 1.
    pub stick_dead_zone: f32,
    /// Ticks a press of the jump button counts for on the ground, while the button stays down.
    pub jump_wait_ticks: u32,
    /// When the stick counts as pushed at once.
    pub stick_push: StickPushDefinition,
    /// What happens when a unit stops the time of all the others.
    #[serde(default)]
    pub time_stop: TimeStopRules,
    /// Pace of the clips of a unit and of the colour added to it while a hit holds it, 1 being the usual one.
    pub held_pace: f32,
    /// How the bodies that rest on the ground lean with it.
    pub ground_tilt: GroundTiltDefinition,
    /// Distance units keep from the lower limits of the stage.
    pub wall_margin: f32,
    /// Distance shots can go beyond the sides and the top of the stage.
    pub shot_margin: f32,
    /// Height under which shots are lost.
    pub lowest_shot: f32,
    /// Height of the direction of a wall, from -1 to 1, from which it hangs over what is under it as a ceiling does.
    pub hanging_wall: f32,
    /// When the walls hold a unit between them.
    pub wedge: WedgeDefinition,
    /// How early the units that have feet land.
    pub landing: LandingDefinition,
    /// How they keep them on the ground.
    pub planting: PlantingRules,
    /// Share of the speeds a unit keeps when it touches a slope it cannot land on.
    pub steep_slope_slowdown: f32,
    /// Weight from which nothing pushes a unit.
    pub immovable_weight: f32,
    /// Bulk from which the others can stand on a borg that only carries them while it is large.
    pub least_carrying_bulk: f32,
    /// Distance between two units of a team when a battle starts.
    pub start_spacing: f32,
    /// Distance between two teams that face each other when a battle starts.
    pub start_distance: f32,
    /// Most transitions a unit can take in one tick.
    pub transition_limit: u32,
    /// What a unit starts with.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub start: Assignments,
    /// What changes for every unit at every tick of its own time, before its action.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub tick: Assignments,
    /// What changes right after that, and once more for a unit whose action gives way to another one during its tick:
    /// what the end of an attack lets the unit do.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub follow: Assignments,
    /// What changes for every unit at every tick of the battle, however slow the unit is, once it has moved.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub time: Assignments,
    /// Ways out of the actions, by name.
    #[serde(default)]
    pub transitions: BTreeMap<String, RuleTransition>,
    /// What changes for a unit once an action has started; `unit.role` tells which one.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_action: Assignments,
    /// What changes for a unit that has just appeared.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_arrival: Assignments,
    /// What changes for a unit when something touches it, before what the hit itself changes; `unit.hit` tells how.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_touch: Assignments,
    /// What a hit is worth, whatever it reaches; `unit.hit` tells how the unit hits or is hit.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub hit_worth: Assignments,
    /// What gives the hit points a hit takes from a unit or from something of it, in `unit.damage`.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub hit_damage: Assignments,
    /// What gives the hit points a hit of the unit takes from an obstacle, in `unit.damage`.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub obstacle_damage: Assignments,
    /// What changes for a unit when it is hit, once the damage is known; `unit.hit` tells how.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_hit: Assignments,
    /// The same when what is hit is not the unit, but something that guards it.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_guard: Assignments,
    /// How a unit reacts, after either of them.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub reaction: Assignments,
    /// What changes for a unit when it hits another one; `unit.strike` tells how.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_strike: Assignments,
    /// What changes for a unit when one it has defeated explodes.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub on_kill: Assignments,
    /// What lasts on the units after some hits, by name.
    #[serde(default)]
    pub conditions: BTreeMap<String, ConditionDefinition>,
    /// What the levels of some of them change.
    #[serde(default)]
    pub levels: ConditionLevels,
    /// Share of the damage that remains after some hits in a row, from none.
    #[serde(default)]
    pub combo_resistance: Vec<f32>,
    /// What else changes the damage of the hits.
    #[serde(default)]
    pub damage: DamageDefinition,
    /// What becomes of the joints that aim at nothing.
    #[serde(default)]
    pub joints: JointRules,
    /// What the fields that change the shots do to them.
    #[serde(default)]
    pub shot_changes: BTreeMap<ShotChange, ShotChangeDefinition>,
    /// What the borgs have at the levels that no battle gives them, or nothing for what they have at the nearest level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stray_levels: Option<DefinitionId>,
    /// What the levels past the last one of a borg add, which makes the stray ones count for nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_growth: Option<LevelGrowth>,
    /// What the teams can lose.
    pub force: ForceDefinition,
    /// What the hits of a team gather.
    pub burst: BurstDefinition,
    /// How two units that burst together become one borg.
    pub fusion: FusionRules,
    /// How a player calls another borg of its squad, or nothing when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange: Option<ExchangeDefinition>,
    /// What the obstacles have in common.
    #[serde(default)]
    pub obstacles: ObstacleRules,
    /// What is seen of what happens.
    #[serde(default)]
    pub effects: BattleEffectRules,
    /// The shadows of the units.
    #[serde(default)]
    pub shadows: ShadowRules,
    /// What the trails of the weapons have in common.
    #[serde(default)]
    pub trails: TrailRules,
    /// What is heard.
    #[serde(default)]
    pub sounds: BattleSoundRules,
    /// Free values the scripts of mods can read.
    #[serde(default)]
    pub extra: toml::Table,
}
