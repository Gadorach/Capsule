use serde::{Deserialize, Serialize};

use super::{MarkSign, MarkValue, PlanNumber};
use crate::definition::common::DefinitionId;

/// A way out of a stage, open when all its conditions are met.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StageExit {
    /// The unit looks at its target, or has none.
    pub aimed: bool,
    /// The gun of the stage points at the target, or cannot get closer to it.
    pub gun_aimed: bool,
    /// Widest angle to the target in degrees, on both sides, a unit without target being let out.
    pub within: Option<f32>,
    /// Side its upper body is turned to.
    pub torso: Option<MarkSign>,
    /// Ticks spent in the stage, at least.
    pub ticks: Option<PlanNumber>,
    /// Ticks of the stage in which the unit does not look at its target, at least.
    pub unaimed_ticks: Option<f32>,
    /// Ticks since the attack began, at least.
    pub attack_ticks: Option<f32>,
    /// The stage has lasted as long as a jump whose button is held.
    pub jumped: bool,
    /// Times the clip or the sequence has started again in the stage, at least.
    pub loops: Option<PlanNumber>,
    /// The clip goes back to where it loops in this very tick.
    pub looped: bool,
    /// Longest distance to the target on the ground.
    pub reach: Option<PlanNumber>,
    /// Longest distance to the target in space.
    pub gap: Option<PlanNumber>,
    /// First number of the sequence.
    pub mark: Option<MarkValue>,
    /// Second number of the sequence.
    pub link: Option<MarkValue>,
    /// First number of the sequence of the body, for what the upper body does over it.
    pub body_mark: Option<MarkSign>,
    /// Number of what the sequence has asked for since it started.
    pub signal: Option<u32>,
    /// Share of the way the sequence gives.
    pub drive: Option<MarkSign>,
    /// The last pose of the previous clip has gone.
    pub blended: bool,
    /// The sequence is over, or the clip that takes its place.
    pub finished: bool,
    /// Ticks since the sequence is over, at least.
    pub finished_ticks: Option<f32>,
    /// The sequence has started again by itself.
    pub repeated: bool,
    /// The unit touches the ground.
    pub landed: bool,
    /// The unit is in the air.
    pub airborne: bool,
    /// The unit has been in the air since the attack began.
    pub lifted: bool,
    /// Highest vertical speed.
    pub vertical_speed: Option<f32>,
    /// The unit goes down.
    pub descends: bool,
    /// Highest speed along the heading.
    pub speed: Option<f32>,
    /// The stick starts to be held, or is still held when the unit can already act.
    pub moves: bool,
    /// The jump button is pressed.
    pub jumps: bool,
    /// The special button is pressed.
    pub specials: bool,
    /// The attack button is pressed.
    pub attacks: bool,
    /// The button the stages listen to has been pressed since one of them does.
    pub pressed: bool,
    /// The next shot is ready.
    pub reloaded: bool,
    /// The button the stage listens to is held.
    pub held: bool,
    /// The button the stage listens to is not held.
    pub released: bool,
    /// The power of the unit lasts.
    pub powered: bool,
    /// Ammunition that must be left.
    pub has: Option<String>,
    /// Ammunition that must be over.
    pub lacks: Option<String>,
    /// Parts of the body that must all be away.
    pub lost: Vec<String>,
    /// Parts of the body that must all be there.
    pub whole: Vec<String>,
    /// Name in `extra` of parts of the body, one of which at least must be there.
    pub carries: Option<String>,
    /// The attack began without any ammunition left for it.
    pub missed: bool,
    /// The swing of the unit has touched something.
    pub touched: bool,
    /// Ticks since the swing of the unit has touched something, at least.
    pub touched_ticks: Option<f32>,
    /// Ticks in which its swings have touched something since the attack began, at least.
    pub touches: Option<u32>,
    /// The near attack before this one has touched something.
    pub struck: bool,
    /// Something stops the unit, which covers less than half the distance of its speed.
    pub blocked: bool,
    /// How many ticks of its stage something can stop it for before it leaves.
    pub blocked_ticks: u32,
    /// The unit looks where it goes.
    pub straight: bool,
    /// The unit has no target.
    pub blind: bool,
    /// The target is an ally.
    pub ally: bool,
    /// Height of the middle of the unit above its feet, which the body of its target must reach.
    pub level: Option<f32>,
    /// The target is out of the reach of the upper body.
    pub behind: bool,
    /// Stances or actions of which the legs must have one, or had one before the attack, or nothing for all of them.
    pub stances: Vec<String>,
    /// Times the way out can be taken in the attack.
    pub times: Option<PlanNumber>,
    /// Names of the stages that can follow, chance choosing one, or nothing for the next stage.
    ///
    /// When another attack follows, this is the stage it begins with, or nothing for the first one.
    pub to: Vec<String>,
    /// The unit loses its speeds there, except the one of a fall.
    pub stops: bool,
    /// The unit neither turns nor moves by itself in the tick it leaves this way, and keeps its speeds.
    ///
    /// A unit that is `aimed` still ends its turn.
    pub stays: bool,
    /// The unit leaves before its clip goes on, with the `mark` and the `link` that one had at the end of the last tick.
    pub before_clip: bool,
    /// The stage that follows moves the unit in the very tick this one ends, instead of the next one.
    ///
    /// A unit that is `aimed` leaves then as soon as it can end its turn.
    pub moves_at_once: bool,
    /// The unit looks at its place before it moves, so that the stage ends in that very tick instead of the next one.
    ///
    /// A unit that is `aimed` leaves then as soon as it can end its turn.
    pub is_seen_at_once: bool,
    /// The unit is upright at once.
    pub levels: bool,
    /// What is seen when the stage ends this way.
    pub effects: Vec<DefinitionId>,
    /// Role of the action that follows when the attack ends here, `end` choosing what suits a unit that stops.
    ///
    /// `hover` chooses what suits a unit that stays in the air by itself.
    /// `jump` chooses the jump that suits where the unit is once its last movement is over.
    /// `stand` leaves the unit upright on the floor, even after an attack that began in the air, or makes it fall.
    pub over: Option<String>,
    /// Ticks the unit cannot attack when the attack ends here, instead of the ones of the attack.
    pub recovery: Option<u32>,
}
