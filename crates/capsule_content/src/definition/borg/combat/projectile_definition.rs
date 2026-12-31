use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toml::Table;

use super::{
    BeamDefinition, HomingDefinition, LinkDefinition, LobDefinition, ProjectilePiece, PullDefinition,
    PulledEnd, RayDefinition, RunnerDefinition, UnaimedDirection,
};
use crate::asset::AssetReference;
use crate::definition::audio::SoundName;
use crate::definition::common::DefinitionId;
use crate::definition::jet::JetDefinition;
use crate::definition::trail::TrailDefinition;

/// Name of the piece that has none of its own.
const FIRST_PIECE: &str = "piece";

/// Something a borg shoots or throws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileDefinition {
    /// Ammunition it takes, or nothing when it is free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammunition: Option<String>,
    /// Whether the player is told that nothing is left when it is asked for in vain.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells_lack: bool,
    /// Lowest level of its borg at which it leaves, the first one being 0, or nothing when every level shoots it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_level: Option<i32>,
    /// Whether its borg fights with its other side when it leaves, or nothing when both sides shoot it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fights_mirrored: Option<bool>,
    /// Projectiles that leave with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    /// Projectiles that take its place in turn, one at each shot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_turn: Vec<String>,
    /// Whether the first of them whose parts are all on the body leaves each time, instead of each one in turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_there: bool,
    /// Whether the one that leaves is the one of the shots left, the first one being the last shot, instead of each one in
    /// turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_counted: bool,
    /// Whether it only leaves a unit that stands on the floor of the stage, and not in the air or on something.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leaves_floor: bool,
    /// Projectile that takes its place when the unit plays the mirror of its pose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<String>,
    /// Part of the body it leaves from, which must be there, instead of a joint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Joint it leaves from, or nothing to leave from the feet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<usize>,
    /// Joints one of which it leaves from instead, the nearest one to its target, unless the target is above it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub higher_joints: Vec<usize>,
    /// Position relative to the joint.
    #[serde(default)]
    pub offset: [f32; 3],
    /// Distance from there to where it starts, along its direction.
    #[serde(default)]
    pub start: f32,
    /// Distance covered in the first tick.
    #[serde(default)]
    pub speed: f32,
    /// What each tick adds to the speed.
    #[serde(default)]
    pub acceleration: f32,
    /// Speed it cannot go beyond, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum_speed: Option<f32>,
    /// Whether the acceleration that brings it to that speed can take it beyond for one tick.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overshoots: bool,
    /// Whether its speed changes before its first movement.
    #[serde(default)]
    pub accelerates_first: bool,
    /// Whether it already covers a tick of its way in the one it leaves in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moves_at_once: bool,
    /// What the size of the hits and of the model is multiplied by.
    #[serde(default = "usual_size")]
    pub size: f32,
    /// What the size of its hits is multiplied by instead, for a model that is drawn larger than what it strikes with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike_size: Option<f32>,
    /// What the size of the hits and of the model is also multiplied by along each of its axes.
    #[serde(default = "even")]
    pub proportions: [f32; 3],
    /// Ticks before it disappears.
    #[serde(default = "endless")]
    pub lifetime: u32,
    /// Direction it leaves in, relative to its joint, or nothing to follow the front of the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<[f32; 3]>,
    /// Another joint than its own whose axes give that direction, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_joint: Option<usize>,
    /// Whether that direction turns around the height of its joint as much as the upper body does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turns_with_torso: bool,
    /// Direction of its height when it leaves, relative to its joint, which it keeps as it turns.
    /// Without it, its height is as close to the vertical as it can be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_axis: Option<[f32; 3]>,
    /// Another joint than its own whose axes give that direction, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_joint: Option<usize>,
    /// Angles it is turned by around its own axes once it points along its way, in degrees.
    /// The one around Z comes first, then the one around X.
    #[serde(default)]
    pub turn: [f32; 3],
    /// Direction it leaves in when it is not aimed at a target.
    #[serde(default)]
    pub unaimed: UnaimedDirection,
    /// Widest angle between that direction and a target it is aimed at, in degrees.
    #[serde(default)]
    pub aim_angle: f32,
    /// Position it goes to, relative to its target and along the axes of its joint.
    #[serde(default)]
    pub target_offset: [f32; 3],
    /// How it follows its target, or nothing to go straight on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homing: Option<HomingDefinition>,
    /// Whether it follows its target from any distance.
    #[serde(default)]
    pub follows_from_afar: bool,
    /// How it falls, or nothing to stay on its way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lob: Option<LobDefinition>,
    /// How it stays on its unit instead of flying, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ray: Option<RayDefinition>,
    /// Hits it carries, by their name in the swings of the borg, or nothing when it strikes nobody.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub swing: String,
    /// Swing its behaviour makes it strike with later, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later_swing: Option<String>,
    /// Whether what it strikes counts as struck by the attack of its unit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikes_for_unit: bool,
    /// Hit points it can lose before it ends as it does once it has lasted its ticks, if it can be destroyed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<f32>,
    /// Whether shooting it again while it is still there gives it its hit points back instead of adding another one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub renews: bool,
    /// Most of them its unit can have at once, the oldest one ending when another one leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most: Option<usize>,
    /// What it weighs against what touches its solid volumes, or nothing when anything pushes it away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    /// What its unit calls to make it do something, which only the first one that is there hears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// Whether it is a part of its unit, which is seen through as long as the rest of its unit is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_body_part: bool,
    /// Whether what looks for a way around the obstacles of the stage goes around its solid volumes too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_obstacle: bool,
    /// Whether it only turns around the vertical line, wherever it goes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stays_upright: bool,
    /// Whether what strikes it cannot strike the unit that shot it any more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub covers_owner: bool,
    /// Model that shows it, if one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<AssetReference>,
    /// Piece of a scene that shows it, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<ProjectilePiece>,
    /// Other pieces that show it, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other_pieces: BTreeMap<String, ProjectilePiece>,
    /// What runs along the line it draws, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runners: Option<RunnerDefinition>,
    /// How it stretches from the place it leaves, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beam: Option<BeamDefinition>,
    /// What links it to the unit that shot it, if anything does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkDefinition>,
    /// Parts of the body it is, which the unit has no more once it has left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
    /// Whether it only leaves while its unit aims at a target.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_target: bool,
    /// Ammunition its end gives a shot back to, once the unit has every part that leaves with it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gives_back: Option<String>,
    /// What is heard when it appears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<SoundName>,
    /// Ticks after which that sound is heard again and again, or nothing for once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound_period: Option<u32>,
    /// Name of the sound that goes on as long as it flies or stays on its unit, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_sound: Option<String>,
    /// Ticks it flies or stays on its unit before that sound.
    #[serde(default)]
    pub silent_ticks: u32,
    /// Jet that pushes it, which is always lit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jet: Option<JetDefinition>,
    /// Trails it leaves, its ends being relative to its model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trails: Vec<TrailDefinition>,
    /// Flash that appears where it leaves, as a line of those of the rules, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muzzle: Option<usize>,
    /// Whether it leaves a mark where it meets the floor, a wall or the ceiling.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub marks_walls: bool,
    /// Projectiles that appear where it strikes something or meets a wall, by role.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bursts_into: BTreeMap<String, String>,
    /// Whether they appear where it touches what it strikes rather than where it is.
    #[serde(default)]
    pub bursts_at_contact: bool,
    /// Projectiles that appear where it is once it has lasted its ticks, by role.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ends_as: BTreeMap<String, String>,
    /// What it does besides flying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<DefinitionId>,
    /// Whether it leaves the double of the unit, and only while the unit has one.
    #[serde(default)]
    pub leaves_double: bool,
    /// Whether it stays when the unit that shot it leaves.
    #[serde(default)]
    pub outlives_owner: bool,
    /// Whether the floor, the walls and the ceiling do not stop it.
    #[serde(default)]
    pub crosses_walls: bool,
    /// Whether what pulls the projectiles to it pulls this one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_pulled: bool,
    /// What it leaves where it comes to what pulls it.
    #[serde(default, skip_serializing_if = "PulledEnd::vanishes")]
    pub once_pulled: PulledEnd,
    /// How it pulls the others to it while its behaviour makes it do so, if it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<PullDefinition>,
    /// Values only its behaviour reads.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub extra: Table,
}

impl ProjectileDefinition {
    /// A projectile that goes straight on at one speed, in front of the unit, and that nothing shows.
    #[must_use]
    pub fn straight(speed: f32, lifetime: u32, swing: String) -> Self {
        Self {
            ammunition: None,
            from_level: None,
            fights_mirrored: None,
            with: Vec::new(),
            in_turn: Vec::new(),
            first_there: false,
            is_counted: false,
            leaves_floor: false,
            mirrored: None,
            part: None,
            joint: None,
            higher_joints: Vec::new(),
            offset: [0.0; 3],
            start: 0.0,
            speed,
            acceleration: 0.0,
            maximum_speed: None,
            overshoots: false,
            accelerates_first: false,
            moves_at_once: false,
            size: usual_size(),
            strike_size: None,
            proportions: even(),
            lifetime,
            axis: None,
            axis_joint: None,
            turns_with_torso: false,
            height_axis: None,
            height_joint: None,
            turn: [0.0; 3],
            unaimed: UnaimedDirection::Axis,
            aim_angle: 0.0,
            target_offset: [0.0; 3],
            homing: None,
            follows_from_afar: false,
            lob: None,
            ray: None,
            swing,
            later_swing: None,
            strikes_for_unit: false,
            health: None,
            renews: false,
            at_most: None,
            weight: None,
            answers: None,
            is_body_part: false,
            is_obstacle: false,
            stays_upright: false,
            covers_owner: false,
            model: None,
            piece: None,
            other_pieces: BTreeMap::new(),
            runners: None,
            beam: None,
            link: None,
            takes: Vec::new(),
            needs_target: false,
            tells_lack: false,
            gives_back: None,
            sound: None,
            sound_period: None,
            held_sound: None,
            silent_ticks: 0,
            muzzle: None,
            marks_walls: false,
            bursts_into: BTreeMap::new(),
            bursts_at_contact: false,
            ends_as: BTreeMap::new(),
            behaviour: None,
            leaves_double: false,
            outlives_owner: false,
            crosses_walls: false,
            is_pulled: false,
            once_pulled: PulledEnd::Vanishes,
            pull: None,
            jet: None,
            trails: Vec::new(),
            extra: Table::new(),
        }
    }

    /// Names of what it leaves when it ends.
    pub fn remains(&self) -> impl Iterator<Item = &str> {
        self.bursts_into
            .values()
            .chain(self.ends_as.values())
            .map(String::as_str)
    }

    /// Every part of the body that must be there for it to leave.
    pub fn needed_parts(&self) -> impl Iterator<Item = &str> {
        self.takes.iter().chain(&self.part).map(String::as_str)
    }

    /// Every piece that shows it.
    pub fn pieces(&self) -> impl Iterator<Item = &ProjectilePiece> {
        let runners = self.runners.iter().map(|runners| &runners.piece);
        let ends = self.link.iter().flat_map(|link| link.ends.values());
        self.own_pieces().chain(runners).chain(ends)
    }

    /// The pieces that show it once each.
    pub fn own_pieces(&self) -> impl Iterator<Item = &ProjectilePiece> {
        self.named_pieces().map(|(_, piece)| piece)
    }

    /// The pieces that show it once each, with their names, the first one having the name of its field.
    pub fn named_pieces(&self) -> impl Iterator<Item = (&str, &ProjectilePiece)> {
        let others = self.other_pieces.iter();
        let others = others.map(|(name, piece)| (name.as_str(), piece));
        self.piece.iter().map(|piece| (FIRST_PIECE, piece)).chain(others)
    }
}

const fn usual_size() -> f32 {
    1.0
}

const fn even() -> [f32; 3] {
    [1.0; 3]
}

/// Ticks of something nothing ends.
const fn endless() -> u32 {
    u32::MAX
}
