use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    CameraPath, EndDefinition, HeldView, RovingDefinition, ShotRules, SwiftFollow, TargetView,
    VeilDefinition, ViewLayout,
};
use crate::definition::common::DefinitionId;

/// How the camera follows a unit.
///
/// The distance and the height of the point it looks at belong to each borg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraDefinition {
    /// Vertical field of view, in degrees.
    pub field_of_view: f32,
    /// Nearest distance drawn.
    pub near: f32,
    /// Farthest distance drawn.
    pub far: f32,
    /// Angle above the horizon the camera settles at, in degrees.
    pub pitch: f32,
    /// Steepest angle above or under the horizon, in degrees.
    pub maximum_pitch: f32,
    /// Steepest angle when the target is where the camera looks, in degrees.
    pub near_pitch: f32,
    /// What the steepest angle gains for each height of the unit between it and its target, in degrees.
    pub pitch_gain: f32,
    /// Distance the camera starts from, in farthest distances of the borg.
    pub start_distance: f32,
    /// How much of the size of a borg the distances of the camera follow, from 0 to 1.
    pub size_share: f32,
    /// Share of the way to its height the point the camera looks at covers each tick.
    pub focus_follow: f32,
    /// Share of the horizontal distance to its place the camera covers each tick.
    pub horizontal_follow: f32,
    /// Share of the vertical distance to its place the camera covers each tick.
    pub vertical_follow: f32,
    /// Share of the excess the camera covers each tick when it is too near or too far.
    pub distance_follow: f32,
    /// How it keeps the target of the unit in front of it.
    pub target: TargetView,
    /// How it keeps the target ahead while the unit suddenly goes away.
    pub swift: SwiftFollow,
    /// How it is held back when something sends its unit to another place.
    #[serde(default)]
    pub held: HeldView,
    /// How it sees through what hides the unit it follows.
    pub veil: VeilDefinition,
    /// How it shows the unit the plan of a battle asks for.
    pub watch: CameraPath,
    /// How it shows the first borg of its player that becomes a giant, by stage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub openings: BTreeMap<DefinitionId, CameraPath>,
    /// How it shows for a moment what a unit does.
    pub shots: ShotRules,
    /// How it shows the end of a battle.
    pub end: EndDefinition,
    /// How it goes from unit to unit while nobody plays.
    #[serde(default)]
    pub roving: RovingDefinition,
    /// How several players share the screen, from the fewest views to the most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<ViewLayout>,
}

impl CameraDefinition {
    /// How a number of players share the screen: the first layout with a view for each of them, or else the last one.
    #[must_use]
    pub fn layout(&self, players: usize) -> ViewLayout {
        let mut layouts = self.layouts.iter();
        let layout = layouts.find(|layout| layout.parts.len() >= players);
        layout.or(self.layouts.last()).cloned().unwrap_or_default()
    }
}
