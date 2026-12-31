use serde::{Deserialize, Serialize};

use super::{PlanNumber, StageDive, StageLeap, StageLift, StageRise, StageShot, StageWay};
use crate::definition::audio::SoundName;
use crate::definition::common::DefinitionId;

/// What changes when a stage starts, everything else staying as it was.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StageStart {
    /// Clip that goes on until the next sequence.
    pub clip: Option<String>,
    /// Sequence whose first clip takes the place of the one that plays, the current sequence going on with its steps.
    pub step_clip: Option<String>,
    /// Whether nothing shows that the unit dashes.
    pub is_quiet: bool,
    /// Ticks the previous pose takes to leave, instead of the ones of the clip or of the sequence.
    pub blend_ticks: Option<PlanNumber>,
    /// Whether the clip stays on its first frame until the previous pose has gone, instead of what the clip says.
    pub waits: Option<bool>,
    /// Whether these two are left aside for a sequence that already plays and that waits for the next attack.
    pub blends_once: bool,
    /// Frame at which the clip begins, instead of what it says.
    pub first_frame: Option<f32>,
    /// Whether its clip already plays in the tick it starts in.
    pub plays_at_once: bool,
    /// Whether the sequence goes on to its next step at once, past the one it waits at.
    pub goes_on: bool,
    /// Whether the unit forgets the `mark` and the `link` of its sequence, which counts again once it gives them anew.
    pub forgets_marks: bool,
    /// Degrees the unit turns at once.
    pub turns_by: f32,
    /// Whether the unit loses its target until the end of the attack.
    pub loses_target: bool,
    /// Speed along the heading.
    pub speed: Option<f32>,
    /// Ticks the way to go takes, which gives the speed.
    pub way_ticks: Option<f32>,
    /// What the way to go is.
    pub way: StageWay,
    /// Share of the way the unit goes, or nothing for the one the sequence gives, or else for all of it.
    pub way_share: Option<f32>,
    /// Whether the unit sets off each time the sequence gives the share of the way, which serves once.
    ///
    /// Otherwise it sets off when the stage starts.
    pub driven: bool,
    /// Whether what the sequence says of the way only counts in the next tick.
    pub drives_late: bool,
    /// Whether the share of the way is the one the sequence gives as the stage starts, which serves then.
    pub takes_drive: bool,
    /// Whether it waits for its sequence to be fully blended to set off.
    pub after_blending: bool,
    /// The same share without any target.
    pub blind_share: Option<f32>,
    /// Speed without any target, whatever the way.
    pub blind_speed: Option<f32>,
    /// Lowest speed the way gives.
    pub least_speed: Option<f32>,
    /// Highest speed the way gives.
    pub highest_speed: Option<PlanNumber>,
    /// Whether the way to a target gives the speed again in each tick of the stage.
    pub renews: bool,
    /// Speed in the direction the unit aims at, up or down, or away from there when it is negative and the stage heads back.
    pub thrust: Option<PlanNumber>,
    /// Change of that speed at each tick, in the same direction.
    pub thrust_change: Option<f32>,
    /// How far down that direction goes at least.
    pub dive: Option<StageDive>,
    /// Change of the speed at each tick.
    pub acceleration: Option<f32>,
    /// The same change, as a share of the speed the unit sets off with.
    pub acceleration_share: Option<f32>,
    /// Speed upwards.
    pub vertical_speed: Option<f32>,
    /// Whether a unit that stands on something else than the floor stays on it, without that speed.
    pub stays_on_carrier: bool,
    /// Change of the vertical speed at each tick.
    pub gravity: Option<PlanNumber>,
    /// Changes of the vertical speed, the last one that applies being taken.
    pub lifts: Vec<StageLift>,
    /// Ticks the speed would take to fade away at the change it gets.
    pub slows_over: Option<f32>,
    /// Ticks the vertical speed would take to fade away at the gravity it gets.
    pub levels_over: Option<f32>,
    /// Hop that gives the vertical speed and the gravity.
    pub rise: Option<StageRise>,
    /// Leap that gives the vertical speed and the gravity.
    pub leap: Option<StageLeap>,
    /// Share of the speed of a jump the unit leaps with, rising as it does as long as the button is held.
    pub jump_share: Option<f32>,
    /// Ticks the gravity of a fall takes to stop the unit as it goes up, which gives its vertical speed.
    pub rise_ticks: Option<f32>,
    /// Whether the gravity becomes the one of a fall.
    pub falls: bool,
    /// Whether the unit gets back the gravity it had before the attack.
    pub weighs: bool,
    /// Share of that gravity the unit gets then, or nothing for all of it.
    pub fall_share: Option<f32>,
    /// Share of every speed and of every change of speed that is left.
    pub speed_share: Option<f32>,
    /// Ticks the unit is powerful for.
    pub power: Option<f32>,
    /// What the unit shoots.
    pub fires: Option<StageShot>,
    /// What the unit calls, which the first thing that answers to it among those it has shot hears.
    pub calls: Option<String>,
    /// Whether the rays it has been holding leave it, even if its sequence goes on.
    pub lets_go: bool,
    /// Whether the gun that aims shoots what it holds.
    pub fires_gun: bool,
    /// Ticks before the next shot, which the unit still waits for when the attack ends sooner.
    pub reload: Option<PlanNumber>,
    /// Weapon the unit uses until its next sequence or the end of the attack, by the number the sequences give it.
    pub weapon: Option<u32>,
    /// Ammunition the unit spends without shooting.
    pub spends: Option<String>,
    /// Sound the unit makes, besides the one of what it shoots.
    pub sound: Option<SoundName>,
    /// Sound it holds for the first tick only.
    pub held_sound: Option<SoundName>,
    /// Ammunition without which these sounds are not heard, or nothing for the one the unit spends.
    pub sound_needs: Option<String>,
    /// Ticks everyone else stands still for.
    pub stops_time: Option<u32>,
    /// Shot of the camera that shows the unit.
    pub camera: Option<DefinitionId>,
    /// Ammunition without which the camera does not show it, or nothing when it always does.
    pub camera_needs: Option<String>,
    /// Colour added to the unit, which starts once.
    pub glow: Option<DefinitionId>,
    /// What the unit shows once.
    pub effects: Vec<DefinitionId>,
    /// Ammunition without which it has neither this colour nor these effects, or nothing when it always does.
    pub look_needs: Option<String>,
    /// Sound the unit makes instead when that ammunition is over.
    pub vain_sound: Option<SoundName>,
    /// Role of the action that follows at once, the stage lasting no longer, `end` choosing what suits a unit that stops.
    pub over: Option<String>,
}
