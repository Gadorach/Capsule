use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::attack::AttackPlan;
use super::chain::ChainDefinition;
use super::combat::{
    AimDefinition, AmmunitionDefinition, AttackRanges, GunDefinition, OpeningDefinition,
    ProjectileDefinition, Resilience, StrikeDefinition, SwingHit, SwingShell, SwingSolid, Volume,
    WeaponDefinition,
};
use super::part::PartDefinition;
use super::sequence::SequenceDefinition;
use super::sounds::BorgSounds;
use super::tactics::BorgTactics;
use super::{
    BodyDefinition, BodyPoint, BorgCamera, BorgSheet, ClipDefinition, FeetDefinition, FusionDefinition,
    MovementDefinition, RoleView,
};
use crate::asset::{AssetReference, PictureReference};
use crate::definition::common::{DefinitionId, LocalisedText};
use crate::definition::jet::JetDefinition;
use crate::definition::shadow::BorgShadow;
use crate::definition::trail::TrailDefinition;

/// A robot the player can control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgDefinition {
    /// Displayed name.
    #[serde(default)]
    pub name: LocalisedText,
    /// Family the borg is listed with.
    pub family: String,
    /// Small picture that stands for the borg in the lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<PictureReference>,
    /// What the borg is weak or resistant to.
    pub affinity: DefinitionId,
    /// Energy the borg takes in a force, by colour.
    #[serde(default)]
    pub energy_cost: BTreeMap<String, u32>,
    /// How rare the borg is, from 0 for the most common, by colour.
    #[serde(default)]
    pub rarity: BTreeMap<String, u32>,
    /// What the screens tell about the borg.
    #[serde(default)]
    pub sheet: BorgSheet,
    /// Hit points for each level, by colour.
    #[serde(default)]
    pub health: BTreeMap<String, Vec<u32>>,
    /// Experience the borg needs to leave each level but the last one.
    #[serde(default)]
    pub experience: Vec<u32>,
    /// Colour the borg has when none is chosen.
    pub default_colour: String,
    /// Model of each colour.
    pub appearances: BTreeMap<String, AssetReference>,
    /// Pictures of its name, by what they are for.
    #[serde(default)]
    pub name_pictures: BTreeMap<String, AssetReference>,
    /// Animation file the clips are taken from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animations: Option<AssetReference>,
    /// Clips played alone, by name, each taking the place of the sequence of the same name.
    #[serde(default)]
    pub clips: BTreeMap<String, ClipDefinition>,
    /// Clips that follow one another during the movements, the attacks and the reactions, by name.
    #[serde(default)]
    pub sequences: BTreeMap<String, SequenceDefinition>,
    /// Sequence of each attack the actions name.
    #[serde(default)]
    pub attacks: BTreeMap<String, String>,
    /// Attacks told as stages, by role.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plans: BTreeMap<String, AttackPlan>,
    /// For each group of joints that can play a sequence of its own, the slots of its joints.
    #[serde(default)]
    pub joint_groups: BTreeMap<String, Vec<usize>>,
    /// For each slot, the slot of the joint on the other side of the body, or its own for a joint in the middle.
    ///
    /// The joints beyond the list are the same on both sides.
    #[serde(default)]
    pub mirrored_joints: Vec<usize>,
    /// Parts of the model held by the body, by name.
    ///
    /// The parts of the model that are not listed stay hidden.
    #[serde(default)]
    pub parts: BTreeMap<String, PartDefinition>,
    /// Joints that hang one from another and swing as the borg moves, by the name of their chain.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub chains: BTreeMap<String, ChainDefinition>,
    /// Frame of the movement its model keeps for its body that it always shows, instead of its first materials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_frame: Option<f32>,
    /// Size of the body.
    pub body: BodyDefinition,
    /// The feet it stands on, or nothing when its place itself is on the floor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feet: Option<FeetDefinition>,
    /// Distances at which the borg attacks in a way or another.
    #[serde(default)]
    pub ranges: AttackRanges,
    /// How the borg aims at its target.
    #[serde(default)]
    pub aim: AimDefinition,
    /// What the borg stands before it reacts to the hits.
    #[serde(default)]
    pub resilience: Resilience,
    /// Parts of the body that can be hit.
    #[serde(default)]
    pub hurt_volumes: Vec<Volume>,
    /// Parts of the body the others aim at, starting with the one they follow.
    #[serde(default)]
    pub target_volumes: Vec<Volume>,
    /// Parts of the body that keep the other borgs away.
    #[serde(default)]
    pub push_volumes: Vec<Volume>,
    /// Parts of the body the others can stand on, where they are flat and face up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carry_volumes: Vec<Volume>,
    /// Whether the allies that stand on it can strike it, and be struck by it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikes_passengers: bool,
    /// Parts of the body that the walls and the obstacles keep out.
    #[serde(default)]
    pub wall_volumes: Vec<Volume>,
    /// What the hits of the borg do, by name.
    #[serde(default)]
    pub strikes: BTreeMap<String, StrikeDefinition>,
    /// Volumes that strike together, by name.
    #[serde(default)]
    pub swings: BTreeMap<String, Vec<SwingHit>>,
    /// Volumes that can be struck while a swing goes on, by the name of the swing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shells: BTreeMap<String, Vec<SwingShell>>,
    /// Volumes that are solid while a swing goes on, by the name of the swing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub solids: BTreeMap<String, Vec<SwingSolid>>,
    /// What the borg can shoot before it has to wait, by name.
    #[serde(default)]
    pub ammunition: BTreeMap<String, AmmunitionDefinition>,
    /// The same at each level of each colour, for a borg whose level or colour changes it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ammunition_levels: BTreeMap<String, Vec<BTreeMap<String, AmmunitionDefinition>>>,
    /// What the attack buttons do, by name.
    #[serde(default)]
    pub weapons: BTreeMap<String, WeaponDefinition>,
    /// What the borg shoots, by name.
    #[serde(default)]
    pub projectiles: BTreeMap<String, ProjectileDefinition>,
    /// Guns that turn to the target by themselves, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub guns: BTreeMap<String, GunDefinition>,
    /// Whether it does something for the allies it aims at.
    #[serde(default)]
    pub helps_allies: bool,
    /// Parts of its body that open to let something in or out, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub openings: BTreeMap<String, OpeningDefinition>,
    /// Distance from an ally the borg comes back at.
    #[serde(default)]
    pub return_distance: f32,
    /// Height above the floor it comes at.
    #[serde(default)]
    pub start_height: f32,
    /// Whether it only comes back at the places the stage has for it.
    #[serde(default)]
    pub returns_at_places: bool,
    /// Whether the machine never aims at it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub escapes_minds: bool,
    /// How the borg moves.
    pub movement: MovementDefinition,
    /// How the camera follows the borg.
    pub camera: BorgCamera,
    /// Where the camera stays instead during some of its actions, by what their roles begin with.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub role_views: BTreeMap<String, RoleView>,
    /// Action the borg uses for each role, a missing role being impossible.
    pub actions: BTreeMap<String, DefinitionId>,
    /// What the borg does all the time besides its actions, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routines: Vec<DefinitionId>,
    /// Joints whose movement its routines follow.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measured_joints: Vec<usize>,
    /// What the machine knows about the borg when it plays it.
    #[serde(default)]
    pub tactics: BorgTactics,
    /// What is heard of the borg besides its clips.
    #[serde(default)]
    pub sounds: BorgSounds,
    /// Jets its body carries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jets: Vec<JetDefinition>,
    /// Trails its weapons can leave, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trails: BTreeMap<String, TrailDefinition>,
    /// Shadows it casts on the floor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shadows: Vec<BorgShadow>,
    /// Points of its body where a power shows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power_points: Vec<BodyPoint>,
    /// What appears on what guards it when this is struck, or nothing for the usual effect of the rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_effect: Option<DefinitionId>,
    /// What appears when it explodes, or nothing for the usual effect of the rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explosion_effect: Option<DefinitionId>,
    /// Borgs it turns into, by the name its actions give them.
    #[serde(default)]
    pub forms: BTreeMap<String, DefinitionId>,
    /// The borg this one is a form of, when it is not a borg of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form_of: Option<DefinitionId>,
    /// The borgs it becomes one with, if there are any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fusion: Option<FusionDefinition>,
    /// Free values the scripts of mods can read.
    #[serde(default)]
    pub extra: toml::Table,
}

impl BorgDefinition {
    /// The same borg, with the clips and the sequences of another one.
    #[must_use]
    pub fn moving_as(&self, mover: &Self) -> Self {
        Self {
            animations: mover.animations.clone(),
            clips: mover.clips.clone(),
            sequences: mover.sequences.clone(),
            ..self.clone()
        }
    }

    /// Whether the borg has something of its own at a level, from 0, in a colour.
    #[must_use]
    pub fn has_level(&self, colour: &str, level: i32) -> bool {
        let levels = self.health.get(colour).map_or(0, Vec::len);
        usize::try_from(level).is_ok_and(|level| level < levels)
    }

    /// Hit points in a colour and at a level, or at the nearest one it has.
    #[must_use]
    pub fn health_at(&self, colour: &str, level: i32) -> Option<u32> {
        nearest(self.health.get(colour)?, level).copied()
    }

    /// How many levels past its last one in a colour a level is, from 0.
    #[must_use]
    pub fn levels_past(&self, colour: &str, level: i32) -> u32 {
        let levels = self.health.get(colour).map_or(0, Vec::len);
        let number = u32::try_from(level).map_or(0, |level| level.saturating_add(1));
        number.saturating_sub(u32::try_from(levels).unwrap_or(u32::MAX))
    }

    /// What it can shoot before it has to wait, by name, in a colour and at a level, or at the nearest one it has.
    #[must_use]
    pub fn ammunition_at(&self, colour: &str, level: i32) -> &BTreeMap<String, AmmunitionDefinition> {
        let levels = self.ammunition_levels.get(colour);
        let ammunition = levels.and_then(|levels| nearest(levels, level));
        ammunition.unwrap_or(&self.ammunition)
    }
}

/// What a level has among those of a list, from 0, or what the nearest one has.
fn nearest<T>(levels: &[T], level: i32) -> Option<&T> {
    levels
        .get(usize::try_from(level).unwrap_or_default())
        .or(levels.last())
}
