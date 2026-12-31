use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::borg::ClipMirror;
use capsule_content::definition::borg::part::ShownPart;
use capsule_content::definition::borg::sequence::{CameraCue, NO_SWING};
use capsule_content::definition::borg::sounds::SoundCue;
use capsule_content::definition::common::DefinitionId;
use capsule_model::trail::TrailPlaces;
use glam::Vec3;
use rhai::{INT, ImmutableString};

use super::{
    ActiveSwing, AnimationState, GunState, LimbRequest, LimbState, ProfileClip, SequenceState, StepFate,
    SwingClock, UnitProfile, UnitSound,
};

/// Share of the speed of what a layer plays, unless its action changes it.
const USUAL_PACE: f32 = 1.0;

/// What the whole body, or the upper body, does.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerState {
    /// Name of its action.
    pub action: ImmutableString,
    /// Role its action plays for the borg.
    pub role: ImmutableString,
    /// Stance of its action.
    pub stance: ImmutableString,
    /// Ticks since its action started.
    pub ticks: INT,
    /// Number of its action, among all those of the unit.
    pub(crate) act: u32,
    /// Number of the clip or of the sequence it plays, among all those of the unit.
    pub(crate) play: u32,
    /// What it plays.
    pub animation: AnimationState,
    /// What the legs play instead, if they do not follow the rest of the body.
    pub legs: Option<LimbState>,
    /// What the wings play instead, in the same way.
    pub wings: Option<LimbState>,
    /// Where it is in a sequence.
    pub sequence: SequenceState,
    /// Part of the model each held part was to show when its clip started, if it was not the usual one.
    pub(crate) left_parts: BTreeMap<String, ShownPart>,
    /// Times the steps of its sequences have said how far the unit goes since its action started.
    pub drive_count: INT,
    /// How far its sequence says that the unit goes as soon as it stops waiting.
    pub(crate) held_drive: Option<f32>,
    /// Swing that strikes.
    pub swing: Option<ActiveSwing>,
    /// How far the root of its clip has gone in this tick, relative to the unit.
    pub movement: Vec3,
    /// How far the root of its clip went in the last tick it played, which stays once the clip has stopped.
    pub(crate) last_movement: Vec3,
    /// Whether what it plays waits, with what is left of the pose before it.
    pub is_paused: bool,
    /// Whether the upper body takes the legs with it.
    pub covers_legs: bool,
    /// Share of its speed that what it plays goes at.
    pub pace: f32,
    /// Share of its speed that what it plays goes at once the pose before has left, if it is not its pace.
    pub blended_pace: Option<f32>,
    /// Pace it has already gone at in this tick.
    pub(crate) gone_pace: f32,
    /// What it played before this tick, when the pose before has left in it.
    pub(crate) last_blending: Option<AnimationState>,
    /// Whether what it plays goes at its new pace in this very tick, even when it has just started.
    pub plays_at_once: bool,
    /// How far its action has turned joints to the left, in degrees, by the slot of the joint.
    pub joint_turns: BTreeMap<usize, f32>,
    /// Ammunition its action keeps from coming back.
    pub halted: Vec<ImmutableString>,
    /// Whether its action hides the unit.
    pub is_hidden: bool,
    /// Whether its action takes the shadows of the unit away.
    pub hides_shadow: bool,
    /// Whether its action keeps everything from touching the unit, and the others from aiming at it.
    pub is_untouchable: bool,
    /// Whether its action lets the unit go through the others and through what stands on the stage.
    pub is_passing: bool,
    /// Whether its action lets the unit go through the walls and the ceilings of the stage.
    pub passes_walls: bool,
    /// Gun its action uses.
    pub gun: GunState,
    /// Jets that burn, by number.
    pub jets: BTreeSet<u32>,
    /// The trails its weapons leave, with their names in the borg.
    pub trails: Vec<(String, TrailPlaces)>,
    /// What its sequences have let cut its action short.
    pub opened: BTreeSet<String>,
    /// What its sequences keep from cutting its action short.
    pub closed: BTreeSet<String>,
    /// Whether the unit steps heavily in this tick.
    pub(crate) treads: bool,
    /// Whether a step has made the unit lose its speed, until the unit does.
    pub(crate) stops: bool,
    /// Whether it still plays what the whole body did when it started, whose steps then only count for the body.
    pub(crate) follows_body: bool,
    /// Side its sequence has made the unit fight on.
    pub(crate) side: ClipMirror,
    /// Sounds the steps of its sequences make in this tick.
    pub(crate) step_sounds: Vec<UnitSound>,
    /// What its steps have asked to shoot, until the unit takes it.
    pub(crate) step_shots: Vec<String>,
    /// What the steps that started show.
    pub(crate) step_sights: Vec<DefinitionId>,
    /// What the step it has just started asks the camera to show.
    pub(crate) camera: Option<CameraCue>,
    /// Sounds its clips make in this tick.
    pub(crate) cues: Vec<SoundCue>,
    /// Jets to light up instead of the ones that burn.
    pub(crate) wanted_jets: Option<BTreeSet<u32>>,
    /// What the legs start alone as soon as possible.
    pub(crate) wanted_legs: Option<LimbRequest>,
    /// What the wings start alone as soon as possible.
    pub(crate) wanted_wings: Option<LimbRequest>,
    /// Clip to start as soon as possible.
    pub(crate) wanted_clip: Option<ImmutableString>,
    /// Sequence whose first clip has to take the place of the one that plays, the current sequence going on.
    pub(crate) wanted_step_clip: Option<ImmutableString>,
    /// Sequence to start as soon as possible.
    pub(crate) wanted_sequence: Option<ImmutableString>,
    /// Whether to go to the next step of its sequence at once.
    pub(crate) wants_next_step: bool,
    /// Ticks the current pose takes to leave when the wanted sequence starts, instead of the ones of its clip.
    pub(crate) wanted_blend: Option<u32>,
    /// Frame the wanted clip or sequence starts on, instead of its own.
    pub(crate) wanted_frame: Option<f32>,
    /// Whether what starts stays on its first frame until the current pose has left, instead of what its clip says.
    pub(crate) wanted_wait: Option<bool>,
}

impl Default for LayerState {
    fn default() -> Self {
        Self {
            action: ImmutableString::default(),
            role: ImmutableString::default(),
            stance: ImmutableString::default(),
            ticks: 0,
            act: 0,
            play: 0,
            animation: AnimationState::default(),
            legs: None,
            wings: None,
            sequence: SequenceState::default(),
            left_parts: BTreeMap::new(),
            drive_count: 0,
            held_drive: None,
            swing: None,
            movement: Vec3::ZERO,
            last_movement: Vec3::ZERO,
            is_paused: false,
            covers_legs: false,
            pace: USUAL_PACE,
            blended_pace: None,
            gone_pace: 0.0,
            last_blending: None,
            plays_at_once: false,
            joint_turns: BTreeMap::new(),
            halted: Vec::new(),
            is_hidden: false,
            hides_shadow: false,
            is_untouchable: false,
            is_passing: false,
            passes_walls: false,
            gun: GunState::default(),
            jets: BTreeSet::new(),
            trails: Vec::new(),
            opened: BTreeSet::new(),
            closed: BTreeSet::new(),
            treads: false,
            stops: false,
            follows_body: false,
            side: ClipMirror::Kept,
            step_sounds: Vec::new(),
            step_shots: Vec::new(),
            step_sights: Vec::new(),
            camera: None,
            cues: Vec::new(),
            wanted_jets: None,
            wanted_legs: None,
            wanted_wings: None,
            wanted_clip: None,
            wanted_step_clip: None,
            wanted_sequence: None,
            wants_next_step: false,
            wanted_blend: None,
            wanted_frame: None,
            wanted_wait: None,
        }
    }
}

impl LayerState {
    /// Starts an action.
    pub(crate) fn begin(&mut self, role: ImmutableString, action: ImmutableString, stance: ImmutableString) {
        self.action = action;
        self.role = role;
        self.stance = stance;
        self.ticks = 0;
        self.play = 0;
        self.is_paused = false;
        self.covers_legs = false;
        self.pace = USUAL_PACE;
        self.blended_pace = None;
        self.plays_at_once = false;
        self.animation.forget_speed();
        self.drive_count = 0;
        self.held_drive = None;
        self.swing = None;
        self.joint_turns.clear();
        self.halted.clear();
        self.is_hidden = false;
        self.hides_shadow = false;
        self.is_untouchable = false;
        self.is_passing = false;
        self.passes_walls = false;
        self.gun = GunState::default();
        self.jets.clear();
        self.trails.clear();
        self.opened.clear();
        self.closed.clear();
        self.wanted_jets = None;
        self.wanted_legs = None;
        self.wanted_wings = None;
        self.wanted_clip = None;
        self.wanted_step_clip = None;
        self.wanted_sequence = None;
        self.wants_next_step = false;
        self.wanted_blend = None;
        self.wanted_frame = None;
        self.wanted_wait = None;
    }

    /// Whether the tick belongs to what it is asked to start, and no longer to what it has just played.
    pub(super) fn gives_tick(&self) -> bool {
        let mut wanted = [&self.wanted_sequence, &self.wanted_clip].into_iter().flatten();
        self.plays_at_once && wanted.any(|name| !name.is_empty())
    }

    /// Starts what an action or a script asked for, a sequence taking the place of a clip that is asked for with it.
    ///
    /// What plays at once does so for `ticks`.
    /// Gives whether it has started something.
    pub(crate) fn start_wanted(&mut self, profile: &UnitProfile, ticks: f32) -> bool {
        let start = |request: Option<LimbRequest>, limb: &mut Option<LimbState>| {
            request.is_some_and(|request| {
                let body = LimbState::new(self.animation.clone(), self.sequence.clone());
                request.apply(limb, body, profile)
            })
        };
        let has_legs = start(self.wanted_legs.take(), &mut self.legs);
        let has_wings = start(self.wanted_wings.take(), &mut self.wings);
        let wanted = [self.wanted_sequence.take(), self.wanted_clip.take()];
        let wanted = wanted.into_iter().flatten().find(|name| !name.is_empty());
        let plays_another = wanted.is_some();
        if let Some(name) = wanted {
            self.start_play(name, profile);
        }
        let mut has_started = plays_another;
        if std::mem::take(&mut self.wants_next_step) && !has_started {
            has_started = self.leave_step(profile);
        }
        if let Some(name) = self.wanted_step_clip.take().filter(|_| !has_started) {
            has_started = self.change_clip(&name, profile);
        }
        if let Some(ticks) = self.wanted_blend.take().filter(|_| has_started) {
            self.animation.blend_for(ticks);
        }
        if let Some(waits) = self.wanted_wait.take().filter(|_| has_started) {
            self.animation.wait_for_blend(waits);
        }
        if let Some(frame) = self.wanted_frame.take().filter(|_| has_started) {
            self.animation.go_to(frame);
        }
        for (limb, plays_alone) in [(&mut self.legs, has_legs), (&mut self.wings, has_wings)] {
            if let Some(limb) = limb.as_mut().filter(|_| has_started && !plays_alone) {
                limb.come_back(&self.animation);
            }
        }
        if std::mem::take(&mut self.plays_at_once) {
            // A pose that had not left yet as the tick began may stay for longer at the new pace.
            let last_blending = self.last_blending.take().filter(|_| !has_started);
            let has_waited = !has_started && last_blending.is_none() && self.gone_pace == 0.0;
            let gone_pace = if has_started || last_blending.is_some() {
                0.0
            } else {
                self.gone_pace
            };
            if let Some(animation) = last_blending {
                self.animation = animation;
            }
            // A clip that follows the turn of the upper body plays the tick it starts in, even when its action holds it.
            let pace = if has_started && self.is_turned(profile) {
                USUAL_PACE
            } else {
                self.going_pace()
            };
            let ticks = ticks * (pace - gone_pace);
            // What waited goes on with its sequence too.
            if has_waited {
                self.sequence.step_ticks += ticks * self.animation.speed();
            }
            if !has_waited || !self.follow_steps(profile) {
                self.play_on(profile, ticks);
            }
        }
        // The jets of an action burn with the ones its sequence lights up at the same time.
        if let Some(jets) = self.wanted_jets.take() {
            self.jets.retain(|_| plays_another);
            self.jets.extend(jets);
        }
        has_started
    }

    /// Starts a clip the borg has on its own, or the sequence of its name.
    fn start_play(&mut self, name: ImmutableString, profile: &UnitProfile) {
        let left_parts = self.wanted_parts(profile);
        self.jets.clear();
        self.trails.clear();
        self.follows_body = false;
        self.animation.forget_sequence();
        if let Some(swing) = &mut self.swing {
            swing.leave_sequence(profile.swing(&swing.name));
        }
        if let Some(clip) = profile.clips.get(name.as_str()) {
            self.start_clip(name, clip);
            self.sequence = self.sequence.followed_by(None, profile);
        } else {
            self.sequence = self.sequence.followed_by(Some(name), profile);
            let has_clip = self.start_step(profile, 0);
            // What a sequence without a clip of its own goes on with does not wait.
            self.plays_at_once |= !has_clip && !self.sequence.is_finished;
        }
        self.left_parts = left_parts;
    }

    /// Plays one tick.
    pub(crate) fn advance(&mut self, profile: &UnitProfile, ticks: f32) {
        self.movement = Vec3::ZERO;
        self.animation.is_looping = false;
        self.sequence.has_repeated = false;
        self.last_blending = None;
        self.held_drive = None;
        self.gone_pace = if self.is_paused { 0.0 } else { self.going_pace() };
        let ticks = ticks * self.gone_pace;
        if ticks == 0.0 {
            self.held_drive = self.sequence.held_drive(profile, &self.animation);
            return;
        }
        self.sequence.step_ticks += ticks * self.animation.speed();
        if !self.follow_steps(profile) {
            let blending = self.animation.is_blending().then(|| self.animation.clone());
            self.play_on(profile, ticks);
            self.last_blending = blending.filter(|_| !self.animation.is_blending());
        }
        let animation = &self.animation;
        for limb in [&mut self.legs, &mut self.wings] {
            limb.take_if(|limb| !limb.advance(profile, animation, ticks));
        }
    }

    /// Share of its speed that what it plays goes at in this tick.
    fn going_pace(&self) -> f32 {
        let blended_pace = self.blended_pace.filter(|_| !self.animation.is_blending());
        blended_pace.unwrap_or(self.pace)
    }

    /// Lets its clips, its steps and its swing go on for a part of a tick.
    pub(crate) fn creep(&mut self, profile: &UnitProfile, ticks: f32) {
        if self.is_paused {
            return;
        }
        self.sequence.step_ticks += ticks * self.animation.speed();
        if !self.follow_steps(profile) {
            self.play_on(profile, ticks);
        }
        for limb in [&mut self.legs, &mut self.wings].into_iter().flatten() {
            limb.creep(ticks);
        }
        self.follow_swing(profile);
    }

    /// Plays its clip for some ticks, and notes how far that takes the unit and what is heard.
    fn play_on(&mut self, profile: &UnitProfile, ticks: f32) {
        let frame = self.animation.frame();
        let is_blending = self.animation.is_blending();
        self.animation.advance(ticks);
        let current = self.animation.current();
        if let Some(clip) = current.and_then(|moment| profile.clips.get(moment.clip.as_str())) {
            // A clip moves nobody before the previous pose has left.
            if !is_blending {
                let movement = clip.animation.root_movement(frame, self.animation.frame());
                let movement = movement * clip.definition.scale;
                self.movement = if self.animation.is_mirrored {
                    movement.with_x(-movement.x)
                } else {
                    movement
                };
            }
            self.hear(clip);
        }
        self.last_movement = self.movement;
    }

    /// Part of the model each held part shows, when it is not the usual one.
    ///
    /// The previous clip keeps its hands as long as it counts for more than half of the pose.
    /// Those that the step of a clip names itself are also seen in the tick it starts.
    pub(super) fn shown_parts(&self, profile: &UnitProfile) -> BTreeMap<String, ShownPart> {
        if !self.animation.is_mostly_left() {
            return self.wanted_parts(profile);
        }
        let mut parts = self.left_parts.clone();
        if self.animation.has_just_started() {
            parts.extend(self.sequence.parts.clone());
        }
        parts
    }

    /// Part of the model each held part shows once the previous pose has left, when it is not the usual one.
    pub(crate) fn wanted_parts(&self, profile: &UnitProfile) -> BTreeMap<String, ShownPart> {
        let clip = self.animation.current();
        let clip = clip.and_then(|moment| profile.clips.get(moment.clip.as_str()));
        let mut parts = clip.map(|clip| clip.definition.parts.clone()).unwrap_or_default();
        parts.extend(
            self.sequence
                .parts
                .iter()
                .map(|(name, part)| (name.clone(), *part)),
        );
        parts
    }

    /// Shows a clip, which stays on its first frame until the next tick unless it plays at once.
    fn start_clip(&mut self, name: ImmutableString, clip: &ProfileClip) {
        self.movement = Vec3::ZERO;
        self.last_movement = Vec3::ZERO;
        self.animation.start(name, clip);
        self.plays_at_once |= clip.definition.plays_at_once();
        self.hear(clip);
    }

    /// Shows the first clip of a sequence, the current one going on with its steps, and gives whether there is one.
    fn change_clip(&mut self, name: &str, profile: &UnitProfile) -> bool {
        let sequence = profile.sequences.get(name);
        let clip = sequence.and_then(|sequence| profile.step_clip(sequence, 0));
        if let Some((name, clip)) = clip.clone() {
            self.left_parts = self.wanted_parts(profile);
            self.start_clip(name, clip);
        }
        clip.is_some()
    }

    /// Notes the sounds of the current clip whose moment has come.
    fn hear(&mut self, clip: &ProfileClip) {
        let cues = clip.definition.sounds.iter();
        let animation = &self.animation;
        self.cues.extend(
            cues.filter(|cue| animation.has_reached(cue.at, cue.repeats))
                .cloned(),
        );
    }

    /// Starts and ends the hits of its swing.
    pub(crate) fn follow_swing(&mut self, profile: &UnitProfile) {
        let frame = self.animation.unrolled_frame() as u32;
        if let Some(swing) = &mut self.swing {
            swing.follow(profile.swing(&swing.name), SwingClock::Frames(frame));
        }
    }

    /// Goes to the next step of the sequence when the clip has shown the end of the current one.
    ///
    /// Gives whether the clip stays where it is in this tick, because it has just started, because the step counts ticks or
    /// because the sequence is over, after which only a clip that follows the turn of the upper body goes on.
    fn follow_steps(&mut self, profile: &UnitProfile) -> bool {
        match self.sequence.follow(profile, &self.animation) {
            StepFate::Plays => false,
            StepFate::Holds => true,
            StepFate::Over => !self.is_turned(profile),
            StepFate::Ends => self.leave_step(profile) && !std::mem::take(&mut self.plays_at_once),
        }
    }

    /// Whether the current clip is mixed with the ones of an upper body turned to a side.
    fn is_turned(&self, profile: &UnitProfile) -> bool {
        let clip = self
            .animation
            .current()
            .and_then(|moment| profile.clips.get(moment.clip.as_str()));
        clip.is_some_and(|clip| clip.definition.turned.is_some())
    }

    /// Goes to the next step of the sequence.
    ///
    /// Gives whether the clip stays where it is in this tick, as [`Self::follow_steps`] does.
    fn leave_step(&mut self, profile: &UnitProfile) -> bool {
        let name = self.sequence.name.as_deref();
        let Some(sequence) = name.and_then(|name| profile.sequences.get(name)) else {
            return false;
        };
        let Some(next) = self.sequence.next_step(&sequence.definition) else {
            return true;
        };
        let left_parts = self.wanted_parts(profile);
        let starts_clip = self.start_step(profile, next);
        if starts_clip {
            self.left_parts = left_parts;
        }
        starts_clip
    }

    /// Follows what a step says, and gives whether it starts a clip.
    fn start_step(&mut self, profile: &UnitProfile, index: usize) -> bool {
        let name = self.sequence.name.as_deref();
        let Some(sequence) = name.and_then(|name| profile.sequences.get(name)) else {
            return false;
        };
        let Some(step) = sequence.definition.steps.get(index) else {
            return false;
        };
        self.sequence.start_step(index, step);
        self.drive_count += INT::from(step.drive.is_some());
        let clip = profile.step_clip(sequence, index);
        let has_clip = clip.is_some();
        if let Some((name, clip)) = clip {
            self.animation.pass_clip();
            self.start_clip(name, clip);
        }
        self.animation.moves_unit = step.moves_unit.unwrap_or(self.animation.moves_unit);
        self.animation.mirror(step.mirror);
        if self.follows_body {
            return has_clip;
        }
        self.treads |= step.treads;
        self.stops |= step.stops;
        if step.side != ClipMirror::Kept {
            self.side = step.side;
        }
        self.step_shots.extend(step.fires.iter().cloned());
        self.step_sights.extend(step.shows.iter().cloned());
        self.step_sounds
            .extend(step.sounds.iter().cloned().map(UnitSound::far));
        let restarts = step.restarts.iter();
        self.step_sounds
            .extend(restarts.map(|name| UnitSound::Restarted(name.into())));
        if step.camera.is_some() {
            self.camera.clone_from(&step.camera);
        }
        self.jets.extend(&step.starts_jets);
        self.jets.retain(|jet| !step.stops_jets.contains(jet));
        if step.ends_trails {
            self.trails.clear();
        }
        let is_mirrored = self.animation.is_mirrored;
        let trails = step.starts_trails.iter().map(|name| {
            let trail = profile.borg.trails.get(name).filter(|_| is_mirrored);
            let other = trail.and_then(|trail| trail.mirrored.as_ref());
            (other.unwrap_or(name).clone(), TrailPlaces::default())
        });
        self.trails.extend(trails);
        self.opened.retain(|cancel| !step.closes.contains(cancel));
        self.closed.retain(|cancel| !step.opens.contains(cancel));
        self.opened.extend(step.opens.iter().cloned());
        self.closed.extend(step.closes.iter().cloned());
        if let Some(swing) = &step.swing {
            self.swing = (swing != NO_SWING).then(|| ActiveSwing::new(swing.into()));
        }
        has_clip
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use capsule_content::definition::audio::SoundName;
    use capsule_content::definition::borg::sequence::{SequenceDefinition, SequenceStep, StepLength};
    use capsule_content::definition::borg::{BorgDefinition, ClipPlace, TurnedClips};
    use capsule_model::animation::AnimationClip;
    use capsule_model::skeleton::Skeleton;
    use rhai::Dynamic;

    use super::*;
    use crate::unit::ProfileSequence;
    use crate::unit::still_borg::STILL_BORG;

    const LENGTH: f32 = 6.0;
    const TICK: f32 = 1.0;
    const BORG: &str = r#"
        [clips.slash]
        group = 0
        index = 0
        start_frame = 0
        blend_ticks = 0
        speed = 1
        scale = 1
        moves_unit = false
    "#;

    /// A borg whose sequence plays a clip twice, marks the frame 2 of the first time and launches something then.
    fn profile() -> UnitProfile {
        let borg: BorgDefinition = toml::from_str(&[STILL_BORG, BORG].concat()).expect("a valid borg");
        let clip = ProfileClip {
            definition: borg.clips["slash"].clone(),
            animation: Arc::new(AnimationClip {
                length: LENGTH,
                tracks: BTreeMap::new(),
            }),
            turned: None,
        };
        let step = |mark, lasts| SequenceStep {
            mark: Some(mark),
            lasts,
            fires: if mark == 1 {
                vec!["blade".to_owned()]
            } else {
                Vec::new()
            },
            ..SequenceStep::default()
        };
        let definition = SequenceDefinition {
            steps: vec![
                step(0, StepLength::Frame(2.0)),
                step(1, StepLength::Clip),
                step(2, StepLength::Clip),
            ],
            ..SequenceDefinition::default()
        };
        let clips = vec![Some("slash".into()), None, Some("slash".into())];
        UnitProfile {
            id: "test".parse().expect("a valid name"),
            borg,
            clips: BTreeMap::from([("slash".to_owned(), clip)]),
            sequences: BTreeMap::from([("near".to_owned(), ProfileSequence { definition, clips })]),
            skeleton: Arc::new(Skeleton {
                joints: Vec::new(),
                slots: Vec::new(),
            }),
            chains: Vec::new(),
            script_value: Dynamic::UNIT,
        }
    }

    fn started(profile: &UnitProfile) -> LayerState {
        let mut layer = LayerState {
            wanted_sequence: Some("near".into()),
            ..LayerState::default()
        };
        assert!(layer.start_wanted(profile, TICK));
        layer
    }

    /// The frame and the mark at the end of the tick that starts the sequence, then of the next ones.
    fn played(layer: &mut LayerState, profile: &UnitProfile, ticks: usize) -> Vec<(f32, INT)> {
        let moment = |layer: &LayerState| (layer.animation.frame(), layer.sequence.mark);
        let first = moment(layer);
        let next = (0..ticks).map(|_| {
            layer.advance(profile, 1.0);
            moment(layer)
        });
        std::iter::once(first).chain(next).collect()
    }

    #[test]
    fn a_clip_that_starts_stays_on_its_first_frame_until_the_next_tick() {
        let profile = profile();
        let mut layer = started(&profile);
        let moments = played(&mut layer, &profile, 8);
        assert_eq!((moments[0], moments[1]), ((0.0, 0), (1.0, 0)));
        // The second time, started by a step.
        assert_eq!(&moments[6..], &[(6.0, 1), (0.0, 2), (1.0, 2)]);
    }

    #[test]
    fn a_clip_that_creeps_leaves_its_step_once_it_is_over() {
        let profile = profile();
        let mut layer = started(&profile);
        played(&mut layer, &profile, 1);
        for _ in 0..2 {
            layer.creep(&profile, 0.5);
        }
        assert_eq!((layer.animation.frame(), layer.sequence.mark), (2.0, 0));
        layer.creep(&profile, 0.5);
        assert_eq!(layer.sequence.mark, 1);
    }

    #[test]
    fn an_action_can_begin_a_sequence_further_in_its_clip() {
        let profile = profile();
        let mut layer = LayerState {
            wanted_sequence: Some("near".into()),
            wanted_frame: Some(4.0),
            ..LayerState::default()
        };
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(played(&mut layer, &profile, 1), [(4.0, 0), (5.0, 1)]);
        assert_eq!(layer.wanted_frame, None);
    }

    #[test]
    fn a_step_makes_its_sounds_and_starts_the_held_ones_again() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("its sequence");
        let step = &mut sequence.definition.steps[0];
        step.sounds = vec![SoundName::Number(9)];
        step.restarts = vec!["saw".to_owned()];
        let sounds = started(&profile).step_sounds;
        let expected = [
            UnitSound::far(SoundName::Number(9)),
            UnitSound::Restarted("saw".into()),
        ];
        assert_eq!(sounds, expected);
    }

    #[test]
    fn a_step_ends_on_the_frame_of_the_previous_tick_while_the_clip_goes_on() {
        let profile = profile();
        let mut layer = started(&profile);
        let moments = played(&mut layer, &profile, 4);
        assert_eq!(moments, [(0.0, 0), (1.0, 0), (2.0, 0), (3.0, 1), (4.0, 1)]);
    }

    #[test]
    fn a_step_launches_what_it_says_once() {
        let profile = profile();
        let mut layer = started(&profile);
        let launched = (0..6).map(|_| {
            layer.advance(&profile, 1.0);
            std::mem::take(&mut layer.step_shots).len()
        });
        assert_eq!(launched.collect::<Vec<_>>(), [0, 0, 1, 0, 0, 0]);
    }

    #[test]
    fn the_weapon_and_the_equipment_stay_until_a_step_names_others() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the sequence");
        let mut unarmed = sequence.clone();
        unarmed.definition.steps[2].weapon = Some(0);
        sequence.definition.steps[0].weapon = Some(4);
        sequence.definition.steps[0].equipment = Some(2);
        profile.sequences.insert("far".to_owned(), unarmed);
        let mut layer = started(&profile);
        let held = |layer: &LayerState| (layer.sequence.weapon, layer.sequence.equipment);
        for name in ["far", "slash"] {
            layer.wanted_sequence = Some(name.into());
            assert!(layer.start_wanted(&profile, TICK));
            assert_eq!(held(&layer), (4, 2), "{name}");
        }
        layer.wanted_sequence = Some("far".into());
        assert!(layer.start_wanted(&profile, TICK));
        played(&mut layer, &profile, 7);
        assert_eq!(held(&layer), (0, 2));
    }

    #[test]
    fn a_clip_shows_its_hands_when_it_counts_for_half_of_the_pose() {
        let hand = |name: &str, part| (name.to_owned(), ShownPart::Part(part));
        let mut profile = profile();
        let mut guard = profile.clips["slash"].clone();
        guard.definition.blend_ticks = 5;
        guard.definition.parts = BTreeMap::from([hand("left", 3)]);
        profile.clips.insert("guard".to_owned(), guard);
        let slash = profile.clips.get_mut("slash").expect("the clip");
        slash.definition.parts = BTreeMap::from([hand("left", 2)]);
        // The steps that come before the previous pose has left change nothing.
        let step = SequenceStep {
            lasts: StepLength::Frame(0.0),
            parts: BTreeMap::from([hand("right", 5)]),
            ..SequenceStep::default()
        };
        let sequence = ProfileSequence {
            definition: SequenceDefinition {
                steps: vec![step, SequenceStep::default()],
                ..SequenceDefinition::default()
            },
            clips: vec![Some("guard".into()), None],
        };
        profile.sequences.insert("far".to_owned(), sequence);
        let mut layer = started(&profile);
        layer.wanted_sequence = Some("far".into());
        assert!(layer.start_wanted(&profile, TICK));
        let mut seen = vec![layer.shown_parts(&profile)];
        for _ in 0..2 {
            layer.advance(&profile, 1.0);
            seen.push(layer.shown_parts(&profile));
        }
        let guarding = BTreeMap::from([hand("left", 3), hand("right", 5)]);
        // What the step names itself is seen as it starts.
        let started = BTreeMap::from([hand("left", 2), hand("right", 5)]);
        assert_eq!(
            seen,
            [started, BTreeMap::from([hand("left", 2)]), guarding.clone()]
        );
        assert_eq!(layer.sequence.step, 1);
        // A clip that has not been seen yet still leaves its hands to the next one.
        layer.wanted_sequence = Some("far".into());
        assert!(layer.start_wanted(&profile, TICK));
        layer.wanted_clip = Some("guard".into());
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(layer.shown_parts(&profile), guarding);
    }

    #[test]
    fn the_signals_of_the_steps_stay_until_another_sequence_starts() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the sequence");
        sequence.definition.steps[1].signals = vec![5];
        let mut layer = started(&profile);
        assert!(layer.sequence.signals.is_empty());
        played(&mut layer, &profile, 7);
        assert_eq!(
            (layer.sequence.mark, layer.sequence.signals.as_slice()),
            (2, [5].as_slice())
        );
        layer.wanted_sequence = Some("near".into());
        assert!(layer.start_wanted(&profile, TICK));
        assert!(layer.sequence.signals.is_empty());
    }

    #[test]
    fn a_step_can_make_the_clip_move_the_unit_until_another_one_starts() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the sequence");
        sequence.definition.steps[1].moves_unit = Some(true);
        let mut layer = started(&profile);
        let moves = (0..7).map(|_| {
            let moves = layer.animation.moves_unit;
            layer.advance(&profile, 1.0);
            moves
        });
        assert_eq!(
            moves.collect::<Vec<_>>(),
            [false, false, false, true, true, true, true]
        );
        assert!(!layer.animation.moves_unit);
    }

    #[test]
    fn a_step_that_counts_ticks_holds_the_clip() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the sequence");
        sequence.definition.steps[1].lasts = StepLength::Ticks(2.0);
        let mut layer = started(&profile);
        let moments = played(&mut layer, &profile, 5);
        assert_eq!(&moments[3..], &[(3.0, 1), (3.0, 1), (0.0, 2)]);
    }

    #[test]
    fn the_clip_stays_where_the_sequence_ends() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the sequence");
        sequence.definition.steps.truncate(1);
        let mut layer = started(&profile);
        assert_eq!(
            played(&mut layer, &profile, 5)[2..],
            [(2.0, 0), (2.0, 0), (2.0, 0), (2.0, 0)]
        );
        assert!(layer.sequence.is_finished);
    }

    #[test]
    fn a_clip_stopped_on_a_mark_keeps_the_frame_the_mark_came_with() {
        let profile = profile();
        let mut layer = started(&profile);
        played(&mut layer, &profile, 3);
        layer.pace = 0.0;
        assert_eq!(played(&mut layer, &profile, 2), [(3.0, 1); 3]);
    }

    #[test]
    fn an_action_can_cut_a_step_short() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.wants_next_step = true;
        assert!(!layer.start_wanted(&profile, TICK));
        assert_eq!((layer.animation.frame(), layer.sequence.mark), (0.0, 1));
        layer.wants_next_step = true;
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!((layer.animation.frame(), layer.sequence.mark), (0.0, 2));
    }

    #[test]
    fn a_clip_that_waited_goes_on_in_the_very_tick_its_action_says() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.pace = 0.0;
        assert_eq!(played(&mut layer, &profile, 2), [(0.0, 0); 3]);
        layer.pace = USUAL_PACE;
        layer.plays_at_once = true;
        assert!(!layer.start_wanted(&profile, TICK));
        assert_eq!(played(&mut layer, &profile, 1), [(1.0, 0), (2.0, 0)]);
    }

    #[test]
    fn a_sequence_that_waited_goes_on_in_the_very_tick_its_action_says() {
        const DRIVE: f32 = 0.75;
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the only sequence");
        sequence.definition.steps[1].drive = Some(DRIVE);
        let mut layer = started(&profile);
        assert_eq!(played(&mut layer, &profile, 1)[1], (1.0, 0));
        layer.is_paused = true;
        layer.advance(&profile, TICK);
        assert_eq!((layer.held_drive, layer.sequence.mark), (None, 0));
        layer.animation.go_to(2.0);
        layer.advance(&profile, TICK);
        assert_eq!((layer.held_drive, layer.sequence.mark), (Some(DRIVE), 0));
        layer.is_paused = false;
        layer.plays_at_once = true;
        assert!(!layer.start_wanted(&profile, TICK));
        assert_eq!((layer.sequence.drive, layer.sequence.mark), (DRIVE, 1));
    }

    #[test]
    fn a_tick_only_belongs_to_a_clip_that_is_asked_for_at_once() {
        let named = |name: &str, plays_at_once| LayerState {
            wanted_clip: Some(name.into()),
            plays_at_once,
            ..LayerState::default()
        };
        assert!(named("slash", true).gives_tick());
        assert!(!named("slash", false).gives_tick());
        assert!(!named("", true).gives_tick());
    }

    #[test]
    fn a_clip_that_waits_keeps_what_is_left_of_the_pose_before_it() {
        const BLEND_TICKS: u32 = 4;
        const WAIT_TICKS: usize = 10;
        let profile = profile();
        let mut layer = started(&profile);
        layer.animation.blend_for(BLEND_TICKS);
        played(&mut layer, &profile, 1);
        let left = layer.animation.blend_left();
        layer.is_paused = true;
        played(&mut layer, &profile, WAIT_TICKS);
        assert!(left > 0.0);
        assert!((layer.animation.blend_left() - left).abs() < f32::EPSILON);
        layer.is_paused = false;
        played(&mut layer, &profile, 1);
        assert!(layer.animation.blend_left() < left);
    }

    #[test]
    fn a_clip_that_goes_on_takes_its_new_pace_in_the_very_tick_its_action_says() {
        const SLOW: f32 = 0.25;
        let profile = profile();
        for (before, after) in [(SLOW, USUAL_PACE), (USUAL_PACE, SLOW)] {
            let mut layer = started(&profile);
            layer.pace = before;
            assert_eq!(played(&mut layer, &profile, 1), [(0.0, 0), (before, 0)]);
            layer.pace = after;
            layer.plays_at_once = true;
            assert!(!layer.start_wanted(&profile, TICK));
            assert_eq!(played(&mut layer, &profile, 1), [(after, 0), (after * 2.0, 0)]);
        }
    }

    #[test]
    fn a_pose_that_leaves_too_soon_comes_back_with_the_pace_its_action_says_in_that_tick() {
        const FAST: f32 = 2.0;
        const BLEND_TICKS: u32 = 4;
        let profile = profile();
        let mut layer = started(&profile);
        layer.animation.blend_for(BLEND_TICKS);
        layer.pace = FAST;
        assert_eq!(played(&mut layer, &profile, 2), [(0.0, 0), (FAST, 0), (FAST, 1)]);
        layer.pace = USUAL_PACE;
        layer.plays_at_once = true;
        assert!(!layer.start_wanted(&profile, TICK));
        assert_eq!(
            played(&mut layer, &profile, 2),
            [
                (FAST + USUAL_PACE, 1),
                (FAST + USUAL_PACE, 1),
                (FAST + USUAL_PACE * 2.0, 1)
            ]
        );
    }

    #[test]
    fn a_sequence_without_a_clip_goes_on_with_the_one_that_plays_without_a_pause() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the only sequence");
        let mut rest = sequence.clone();
        rest.definition.steps.remove(0);
        rest.clips.remove(0);
        profile.sequences.insert("rest".to_owned(), rest);
        let mut layer = started(&profile);
        played(&mut layer, &profile, 1);
        layer.wanted_sequence = Some("rest".into());
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(played(&mut layer, &profile, 1), [(2.0, 1), (3.0, 1)]);
    }

    #[test]
    fn a_clip_that_follows_the_turn_of_the_upper_body_plays_in_the_tick_it_starts() {
        let mut profile = profile();
        let clip = profile.clips.get_mut("slash").expect("the only clip");
        let place = |index| ClipPlace {
            name: None,
            group: 0,
            index,
        };
        clip.definition.turned = Some(TurnedClips {
            left: place(1),
            right: place(2),
        });
        let mut layer = started(&profile);
        let moments = played(&mut layer, &profile, 6);
        assert_eq!(moments[0], (1.0, 0));
        assert_eq!(&moments[5..], &[(6.0, 1), (1.0, 2)]);
        // Its action only holds it from the next tick on.
        let mut layer = LayerState {
            wanted_sequence: Some("near".into()),
            pace: 0.0,
            ..LayerState::default()
        };
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(played(&mut layer, &profile, 1), [(1.0, 0); 2]);
    }

    #[test]
    fn a_clip_changes_its_pace_once_the_pose_before_has_left() {
        let mut profile = profile();
        let mut layer = started(&profile);
        layer.blended_pace = Some(0.0);
        assert_eq!(played(&mut layer, &profile, 2), [(0.0, 0); 3]);
        let clip = profile.clips.get_mut("slash").expect("the only clip");
        clip.definition.blend_ticks = 2;
        clip.definition.waits = false;
        let mut layer = LayerState {
            wanted_sequence: Some("near".into()),
            ..layer
        };
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(played(&mut layer, &profile, 3)[1..], [(1.0, 0); 3]);
    }

    #[test]
    fn a_step_can_change_the_side_the_unit_fights_on() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the only sequence");
        sequence.definition.steps[1].side = ClipMirror::Switched;
        let mut layer = started(&profile);
        assert_eq!(layer.side, ClipMirror::Kept);
        played(&mut layer, &profile, 13);
        assert_eq!(layer.side, ClipMirror::Switched);
    }

    #[test]
    fn a_step_that_waits_ends_the_sequence_until_its_action_makes_it_go_on() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the only sequence");
        sequence.definition.steps[0].waits = true;
        let mut layer = started(&profile);
        played(&mut layer, &profile, 5);
        assert_eq!((layer.sequence.is_finished, layer.sequence.mark), (true, 0));
        layer.wants_next_step = true;
        layer.start_wanted(&profile, TICK);
        assert_eq!((layer.sequence.is_finished, layer.sequence.mark), (false, 1));
    }

    #[test]
    fn a_sequence_is_over_the_tick_after_its_last_frame() {
        let profile = profile();
        let mut layer = started(&profile);
        played(&mut layer, &profile, 13);
        assert!(!layer.sequence.is_finished && layer.animation.is_finished());
        layer.advance(&profile, 1.0);
        assert!(layer.sequence.is_finished && !layer.sequence.is_over);
        layer.advance(&profile, 1.0);
        assert!(layer.sequence.is_over);
    }

    #[test]
    fn a_clip_the_borg_has_on_its_own_takes_the_place_of_the_sequence() {
        let mut profile = profile();
        profile
            .clips
            .insert("near".to_owned(), profile.clips["slash"].clone());
        let mut layer = started(&profile);
        assert_eq!(layer.sequence.name, None);
        assert_eq!(played(&mut layer, &profile, 6)[6], (6.0, 0));
        assert!(!layer.sequence.is_finished);
        layer.advance(&profile, 1.0);
        assert!(layer.sequence.is_finished);
    }

    #[test]
    fn a_clip_that_is_asked_for_can_be_a_sequence() {
        let profile = profile();
        let mut layer = LayerState {
            wanted_clip: Some("near".into()),
            ..LayerState::default()
        };
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(layer.sequence.name.as_deref(), Some("near"));
    }

    #[test]
    fn the_clip_of_another_sequence_can_take_the_place_of_the_one_that_plays() {
        let mut profile = profile();
        let near = &profile.sequences["near"];
        let other = ProfileSequence {
            definition: near.definition.clone(),
            clips: near.clips.clone(),
        };
        profile.sequences.insert("other".to_owned(), other);
        let mut layer = started(&profile);
        layer.advance(&profile, 1.0);
        layer.advance(&profile, 1.0);
        let ticks = layer.sequence.step_ticks;
        assert!(layer.animation.frame() > 0.0);
        layer.wanted_step_clip = Some("other".into());
        assert!(layer.start_wanted(&profile, TICK));
        assert_eq!(layer.animation.frame(), 0.0);
        assert_eq!(
            (layer.sequence.name.as_deref(), layer.sequence.step_ticks),
            (Some("near"), ticks)
        );
        layer.wanted_step_clip = Some("far".into());
        assert!(!layer.start_wanted(&profile, TICK));
    }

    #[test]
    fn a_sequence_the_borg_lacks_is_over_at_once() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.wanted_sequence = Some("far".into());
        assert!(layer.start_wanted(&profile, TICK));
        assert!(layer.sequence.is_finished);
    }

    #[test]
    fn the_jets_of_an_action_burn_with_the_ones_of_its_sequence() {
        let mut profile = profile();
        let sequence = profile.sequences.get_mut("near").expect("the only sequence");
        sequence.definition.steps[0].starts_jets = vec![2];
        let mut layer = LayerState {
            wanted_sequence: Some("near".into()),
            wanted_jets: Some(BTreeSet::from([0])),
            ..LayerState::default()
        };
        layer.start_wanted(&profile, TICK);
        assert_eq!(layer.jets, BTreeSet::from([0, 2]));
        layer.wanted_jets = Some(BTreeSet::from([1]));
        layer.start_wanted(&profile, TICK);
        assert_eq!(layer.jets, BTreeSet::from([1]));
    }

    #[test]
    fn what_the_steps_of_the_body_launch_is_launched_once() {
        let profile = profile();
        let body = started(&profile);
        let mut upper = LayerState {
            animation: body.animation.clone(),
            sequence: body.sequence.clone(),
            follows_body: true,
            ..LayerState::default()
        };
        assert_eq!(played(&mut upper, &profile, 3)[3], (3.0, 1));
        assert!(upper.step_shots.is_empty());
        upper.wanted_sequence = Some("near".into());
        upper.start_wanted(&profile, TICK);
        played(&mut upper, &profile, 3);
        assert_eq!(upper.step_shots, ["blade"]);
    }

    #[test]
    fn the_legs_play_a_whole_sequence() {
        let profile = profile();
        let mut layer = LayerState {
            wanted_legs: LimbRequest::read(&"near".into()).ok(),
            ..LayerState::default()
        };
        layer.start_wanted(&profile, TICK);
        let frames = (0..8).map(|_| {
            layer.advance(&profile, 1.0);
            layer.legs.as_ref().map(|legs| legs.animation.frame())
        });
        let expected = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0, 1.0].map(Some);
        assert_eq!(frames.collect::<Vec<_>>(), expected);
        assert!(layer.step_shots.is_empty());
    }

    #[test]
    fn the_wings_play_alone_until_something_new_starts() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.advance(&profile, 2.0);
        let frame = |layer: &LayerState| layer.wings.as_ref().map(|wings| wings.animation.frame());
        layer.wanted_wings = LimbRequest::read(&"slash".into()).ok();
        layer.start_wanted(&profile, TICK);
        assert_eq!((frame(&layer), layer.animation.frame()), (Some(0.0), 2.0));
        layer.advance(&profile, 1.0);
        layer.wanted_sequence = Some("near".into());
        layer.wanted_wings = Some(LimbRequest::GoOn);
        layer.start_wanted(&profile, TICK);
        assert_eq!((frame(&layer), layer.animation.frame()), (Some(1.0), 0.0));
        // The clip has no blending: the wings are back as soon as the body starts something without them.
        layer.wanted_sequence = Some("near".into());
        layer.start_wanted(&profile, TICK);
        layer.advance(&profile, 1.0);
        assert_eq!(layer.wings, None);
    }

    #[test]
    fn the_wings_can_leave_the_body_as_it_starts_something_else() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.advance(&profile, 2.0);
        layer.wanted_sequence = Some("near".into());
        layer.wanted_wings = Some(LimbRequest::GoOn);
        layer.start_wanted(&profile, TICK);
        layer.advance(&profile, 1.0);
        let wings = layer.wings.as_ref().map(|wings| wings.animation.frame());
        assert_eq!((wings, layer.animation.frame()), (Some(3.0), 1.0));
    }

    #[test]
    fn a_clip_can_start_on_another_frame() {
        let profile = profile();
        let mut layer = started(&profile);
        layer.wanted_clip = Some("slash".into());
        layer.wanted_frame = Some(4.0);
        layer.start_wanted(&profile, TICK);
        assert_eq!(layer.animation.frame(), 4.0);
        layer.advance(&profile, 1.0);
        assert_eq!(layer.animation.frame(), 5.0);
        layer.wanted_clip = Some("slash".into());
        layer.start_wanted(&profile, TICK);
        assert_eq!(layer.animation.frame(), 0.0);
    }
}
