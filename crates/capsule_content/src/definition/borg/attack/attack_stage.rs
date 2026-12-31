use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    GlideSlowing, LegsTurning, PlanNumber, StageBounce, StageButton, StageClimb, StageDrift, StageExit,
    StageFlight, StageHeading, StageLowSequence, StageMash, StageMotion, StageNod, StagePace, StageSeek,
    StageSettling, StageStart, StageSteering, StageSway, StageTracking, StageTrail, StageTwirl, StageVolley,
    TurnSpeed,
};
use crate::definition::audio::SoundName;
use crate::definition::common::DefinitionId;

/// A moment of an attack, which goes on until one of its ways out opens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttackStage {
    /// Name the ways out know the stage by.
    pub name: Option<String>,
    /// Name of the stage this one repeats with its own sequences and start, and with its own ways out if it has any.
    pub like: Option<String>,
    /// Sequence the stage starts, or nothing to go on with the current one.
    pub sequence: Option<String>,
    /// Sequence the stage starts instead for each clip, action or stance that the legs have or had before the attack.
    ///
    /// `_left` or `_right` after such a name, or alone without its line, tells the side of the target.
    /// `to_left` and `to_right` only count when the target has changed sides since the stage before.
    /// `powered` comes first, for a unit whose power lasts.
    /// `in_air` tells that the unit is off the ground as the stage starts, wherever its attack started.
    pub sequences: BTreeMap<String, String>,
    /// Sequences the stage starts instead of that one when the target is low, the last one that counts being taken.
    pub lower: Vec<StageLowSequence>,
    /// Whether the side of the target is the one of the stage before, wherever the target is by then.
    pub keeps_side: bool,
    /// Clip the legs start alone with the sequence, which only moves the rest of the body then.
    pub legs_clip: Option<String>,
    /// Whether the legs go on with what they play while the rest of the body starts the sequence.
    pub legs_go_on: bool,
    /// How fast the sequence goes.
    pub pace: StagePace,
    /// When the unit turns to its target.
    pub turns: StageTracking,
    /// Whether a unit that already faces its target is aimed in the tick its attack starts in, instead of the next one.
    pub aims_at_once: bool,
    /// When the unit aims up or down at its target.
    pub pitches: StageTracking,
    /// Share of the way that is left covered by its aim up or down in a tick, instead of a turn as fast as the others.
    pub pitch_share: Option<f32>,
    /// How far up or down the unit can aim, in degrees, or nothing for no limit.
    pub pitch_reach: Option<f32>,
    /// How far before its target it dives, for its size, or nothing to aim at the target itself.
    ///
    /// It goes to a point that is lower than this one by the height of its hips.
    pub dives_before: Option<f32>,
    /// Share of its aim up or down that the unit keeps from a tick to the next one, before it aims again.
    pub pitch_damping: f32,
    /// Share of the same aim that it keeps on top of that when it touches the ground.
    pub ground_pitch_damping: f32,
    /// Share of the same aim that it keeps on top of that while the mark of its sequence is negative.
    pub marked_pitch_damping: f32,
    /// Share of the same aim that it keeps on top of that while its sequence does not aim.
    pub unaimed_pitch_damping: f32,
    /// Widest angle its upper body turns by to its target, in degrees, or 0 when only the whole unit turns.
    pub torso_reach: f32,
    /// How the joint of its waist goes up or down, if it does.
    pub nods: Option<StageNod>,
    /// How fast the unit aims to where it goes when it goes up, in degrees for each tick.
    pub climb_tilt: f32,
    /// Whether its whole body tilts as it aims.
    pub tilts: bool,
    /// Whether only its upper body does, from its waist.
    pub bends: bool,
    /// Turn of the whole unit in a tick as it falls over backwards, in degrees.
    pub tumbles: f32,
    /// Gun of the borg that aims at the target during the stage, by its name.
    ///
    /// It turns once the tick is over, and the unit that aims with it waits for it as long.
    pub gun: Option<String>,
    /// Whether this gun only aims as long as the sequence tells the unit to.
    pub is_gun_signalled: bool,
    /// Jets of the borg that burn from then on, by their numbers, or nothing to leave them as they are.
    pub jets: Option<Vec<u32>>,
    /// Jets that burn instead as soon as the unit touches the ground.
    pub landed_jets: Option<Vec<u32>>,
    /// Distance to the target under which the clip no longer moves the unit by itself.
    pub root_reach: f32,
    /// Whether the clip still moves the unit in the tick that starts under that distance.
    pub root_stops_late: bool,
    /// Call of its sequence after which the clip no longer moves the unit by itself, if there is one.
    pub root_signal: Option<u32>,
    /// Whether the clip leaves the unit where it is.
    pub clip_stays: bool,
    /// Whether the clip moves the unit even if a stage before left it where it was.
    pub clip_moves: bool,
    /// How fast the unit turns.
    pub turn_speed: TurnSpeed,
    /// Share of that turn that it makes in a tick.
    pub turn_share: f32,
    /// Direction the unit turns to, in degrees to the left of its target.
    pub turned_by: f32,
    /// Ticks the stage lasts before its first turn, to the side, up or down.
    pub first_turn: u32,
    /// Ticks from a turn to the next one.
    pub turn_ticks: u32,
    /// Whether the unit always turns to its right, however long that way is.
    pub turns_one_way: bool,
    /// When the legs turn to the target while the upper body attacks.
    pub legs_turn: LegsTurning,
    /// Turn of the unit on itself in a tick, in degrees, while the sequence drives it.
    pub spin: f32,
    /// Joint that turns on itself.
    pub twirl: Option<StageTwirl>,
    /// Share of its running speed it goes at.
    pub run_share: Option<f32>,
    /// The same turn as `spin`, whatever the sequence.
    pub free_spin: f32,
    /// How a unit that turns on itself stops, if it does.
    pub settles: Option<StageSettling>,
    /// Turn that brings the unit back to look where it goes, in degrees for each tick.
    pub straightens: f32,
    /// How the unit turns to where the stick is held.
    pub steers: Option<StageSteering>,
    /// Distance to the target on the ground at which the unit loses it until the end of the attack.
    pub loses_within: f32,
    /// The same distance in space, from the part of its body that aims to the point it climbs to.
    pub loses_gap: f32,
    /// Whether the unit loses its target too when it touches the ground.
    pub loses_when_landed: bool,
    /// Whether the unit loses it too as soon as its swing has touched something.
    pub loses_touched: bool,
    /// Where the speed of the unit goes.
    pub heading: StageHeading,
    /// What the unit moves on.
    pub motion: StageMotion,
    /// Whether a unit that stands stays where it is as long as its move would take it off the ground.
    ///
    /// Its speeds pass meanwhile, so that it slides once it no longer rises.
    pub keeps_ground: bool,
    /// What changes when the stage starts.
    pub start: StageStart,
    /// Sound that goes on as long as the stage does.
    pub held_sound: Option<SoundName>,
    /// Sound the unit makes each time its clip or its sequence starts again.
    pub loop_sound: Option<SoundName>,
    /// Shot of the camera that shows the unit each time its swing touches something.
    pub touch_camera: Option<DefinitionId>,
    /// Colour added to the unit, which starts again at each tick of the stage.
    pub glow: Option<DefinitionId>,
    /// What the unit shows for as long as the stage lasts, asked at each of its ticks.
    pub effects: Vec<DefinitionId>,
    /// Whether the unit stays where it is, its speeds coming back in the next stage.
    pub stands: bool,
    /// Distance to the target on the ground under which the unit stays there too.
    pub stands_within: f32,
    /// The same distance in space.
    pub stands_gap: f32,
    /// Whether the unit hangs still in the air, its vertical speed coming back in the next stage.
    pub hangs: bool,
    /// Ticks the power of the unit is brought back to as long as it has some.
    pub renews_power: Option<f32>,
    /// How pressing buttons makes the stage longer.
    pub mash: Option<StageMash>,
    /// Lowest speed along its heading.
    pub least_speed: f32,
    /// Highest speed along its heading, if there is one.
    pub highest_speed: Option<f32>,
    /// Whether the unit only moves while the sequence drives it.
    pub drives: bool,
    /// Share of the movement the unit had before the attack that it keeps from a tick to the next one.
    pub glide: PlanNumber,
    /// Whether it moves before it turns in the ticks it glides until it is aimed.
    ///
    /// Without a word, only a stage that turns as an aim does turns first.
    pub glides_first: Option<bool>,
    /// How it loses more of that movement near its target, if it does.
    pub glide_slows: Option<GlideSlowing>,
    /// Whether its speeds stay within the limits of the borg.
    pub limited: bool,
    /// Share of its speeds that the unit keeps from a tick to the next one.
    pub damping: f32,
    /// Whether it slows down as much in every tick, however little of its attack passes in it.
    pub slows_each_tick: bool,
    /// Whether that leaves its acceleration as it is.
    pub keeps_acceleration: bool,
    /// Share of its speed along its heading only that it keeps on top of that.
    pub braking: f32,
    /// Share of the same speed that it keeps on top of that when it touches the ground.
    pub ground_damping: f32,
    /// Share of the same speed that it keeps on top of that near its target.
    pub near_damping: f32,
    /// Share of its speeds that it keeps on top of that in each tick its swing touches something.
    pub touched_damping: f32,
    /// Highest speed the unit falls at, or nothing for the one of the borg.
    pub fall_limit: Option<f32>,
    /// Whether the unit no longer goes down from the moment its swing touches something.
    pub touch_holds_up: bool,
    /// Whether the unit no longer aims from the moment its swing touches something, until the next stage.
    pub touch_frees: bool,
    /// Whether the unit can already do anything else, as if it stood or fell, while its sequence goes on.
    pub lets_act: bool,
    /// Whether the unit no longer goes up nor down once it would go down.
    pub holds_height: bool,
    /// Distance to the target under which it is near.
    pub near_reach: PlanNumber,
    /// Distance to the target in space under which it is near too.
    pub near_gap: PlanNumber,
    /// Whether it also keeps that share of its vertical speed there.
    pub near_damps_height: bool,
    /// How the unit flies straight at its target.
    pub flight: Option<StageFlight>,
    /// Speed upwards the unit wins in each tick as long as the pace of the second number of the sequence lasts.
    ///
    /// The unit no longer goes down then.
    pub linked_lift: Option<f32>,
    /// How the unit reaches the height of its target as it goes ahead.
    pub climbs: Option<StageClimb>,
    /// How the unit comes closer and closer to a place above its target.
    pub seeks: Option<StageSeek>,
    /// How the unit goes up and down as it floats.
    pub sways: Option<StageSway>,
    /// How the unit drifts where the stick is held.
    pub drifts: Option<StageDrift>,
    /// How the unit is thrown back by what it has touched.
    pub bounces: Option<StageBounce>,
    /// Whether the unit falls as soon as the sequence lets it.
    pub falls_when_free: bool,
    /// Whether it stops rising as soon as it falls that way.
    pub cuts_rise: bool,
    /// What the unit leaves behind from the first tick after the start of the stage.
    pub trail: Option<StageTrail>,
    /// Whether the gun that aims lets go of the target.
    pub rests_gun: bool,
    /// Ammunition that does not come back meanwhile.
    pub halts: Vec<String>,
    /// What the unit shoots again and again.
    pub volley: Option<StageVolley>,
    /// Whether the gun of the attack stays where it is instead of following the target.
    pub holds_gun: bool,
    /// Whether nobody sees the unit.
    pub is_hidden: bool,
    /// Whether the unit has no shadow.
    pub hides_shadow: bool,
    /// Whether nothing touches the unit, nobody aiming at it either.
    pub is_untouchable: bool,
    /// Whether the unit goes through the others and through what stands on the stage.
    pub passes_units: bool,
    /// Whether the button of the attack pressed during the stage is remembered.
    pub listens: bool,
    /// The button the stage listens to.
    pub button: StageButton,
    /// Ways out, the first that opens being taken.
    pub exits: Vec<StageExit>,
}

impl Default for AttackStage {
    fn default() -> Self {
        Self {
            name: None,
            like: None,
            sequence: None,
            sequences: BTreeMap::new(),
            lower: Vec::new(),
            keeps_side: false,
            legs_clip: None,
            legs_go_on: false,
            pace: StagePace::default(),
            turns: StageTracking::default(),
            aims_at_once: false,
            pitches: StageTracking::default(),
            pitch_share: None,
            pitch_reach: None,
            dives_before: None,
            pitch_damping: 1.0,
            ground_pitch_damping: 1.0,
            marked_pitch_damping: 1.0,
            unaimed_pitch_damping: 1.0,
            torso_reach: 0.0,
            nods: None,
            climb_tilt: 0.0,
            tilts: false,
            bends: false,
            tumbles: 0.0,
            gun: None,
            is_gun_signalled: false,
            jets: None,
            landed_jets: None,
            root_reach: 0.0,
            root_stops_late: false,
            root_signal: None,
            clip_stays: false,
            clip_moves: false,
            turn_speed: TurnSpeed::default(),
            turn_share: 1.0,
            turned_by: 0.0,
            first_turn: 0,
            turn_ticks: 1,
            turns_one_way: false,
            legs_turn: LegsTurning::default(),
            spin: 0.0,
            twirl: None,
            run_share: None,
            free_spin: 0.0,
            settles: None,
            straightens: 0.0,
            steers: None,
            loses_within: 0.0,
            loses_gap: 0.0,
            loses_when_landed: false,
            loses_touched: false,
            heading: StageHeading::default(),
            motion: StageMotion::default(),
            keeps_ground: false,
            start: StageStart::default(),
            held_sound: None,
            loop_sound: None,
            touch_camera: None,
            glow: None,
            effects: Vec::new(),
            stands: false,
            stands_within: 0.0,
            stands_gap: 0.0,
            hangs: false,
            renews_power: None,
            mash: None,
            least_speed: 0.0,
            highest_speed: None,
            drives: false,
            glide: PlanNumber::Exactly(0.0),
            glides_first: None,
            glide_slows: None,
            limited: false,
            damping: 1.0,
            slows_each_tick: false,
            keeps_acceleration: false,
            braking: 1.0,
            ground_damping: 1.0,
            near_damping: 1.0,
            touched_damping: 1.0,
            fall_limit: None,
            touch_holds_up: false,
            touch_frees: false,
            lets_act: false,
            holds_height: false,
            near_reach: PlanNumber::Exactly(0.0),
            near_gap: PlanNumber::Exactly(0.0),
            near_damps_height: false,
            flight: None,
            linked_lift: None,
            climbs: None,
            seeks: None,
            sways: None,
            drifts: None,
            bounces: None,
            falls_when_free: false,
            cuts_rise: false,
            trail: None,
            rests_gun: false,
            halts: Vec::new(),
            volley: None,
            holds_gun: false,
            is_hidden: false,
            hides_shadow: false,
            is_untouchable: false,
            passes_units: false,
            listens: false,
            button: StageButton::default(),
            exits: Vec::new(),
        }
    }
}
