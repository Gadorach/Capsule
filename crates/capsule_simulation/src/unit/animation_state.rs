use std::sync::Arc;

use capsule_content::definition::borg::{ClipMirror, FootPlanting};
use capsule_model::animation::AnimationClip;
use rhai::ImmutableString;

use super::ProfileClip;

/// The tick in which the previous pose is gone, which counts in the time it takes to leave.
const LAST_TICK: f32 = 1.0;
/// Frames played in a tick until a clip of the action chooses another speed.
const USUAL_SPEED: f32 = 1.0;
/// Share of the pose above which the previous clip counts for more than the new one.
const HALF: f32 = 0.5;
/// Share of the pose under which nothing of a clip left long ago shows any more.
const LEAST_SHARE: f32 = 0.001;

/// A moment of a clip.
#[derive(Debug, Clone, PartialEq)]
pub struct AnimationMoment {
    /// Name of the clip in the borg.
    pub clip: ImmutableString,
    /// Moment, in frames.
    pub frame: f32,
    /// Whether left and right are swapped.
    pub is_mirrored: bool,
    /// Turn its upper body was left with, in degrees to the left, or nothing while it follows the one of the unit.
    pub torso_turn: Option<f32>,
}

/// The clip that another one has taken the place of.
#[derive(Debug, Clone, PartialEq)]
struct LeftClip {
    moment: AnimationMoment,
    length: f32,
    loop_frame: Option<f32>,
    /// Whether it goes on playing, at the speed of the clip that has taken its place.
    goes_on: bool,
    /// The pose itself, when it is one of the borg the unit was before.
    pose: Option<Arc<AnimationClip>>,
    /// Share of its pose that remained in the one of the clip after it, once that one was left in turn.
    share: f32,
}

/// What a unit plays, and the pose it leaves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimationState {
    current: Option<AnimationMoment>,
    /// The clip the current one took the place of, then those whose pose was still leaving when they were left in turn.
    previous: Vec<LeftClip>,
    length: f32,
    loop_frame: Option<f32>,
    /// Speed the clips of the action have chosen last, if one has.
    speed: Option<f32>,
    /// Whether the clip has played a tick that the previous pose had already left, as its end only comes in one of them.
    has_played: bool,
    has_looped: bool,
    /// Whether the clip has gone back in the last tick.
    pub is_looping: bool,
    /// Frames of the loops and of the clips that are over, since the sequence started.
    passed_frames: f32,
    /// Whether the sequence has started a clip.
    has_clip: bool,
    /// Ticks played since the clip started, a slowed one being a share of a tick and a hurried one more than a tick.
    ticks: f32,
    /// The frame a tick ago.
    last_frame: f32,
    /// The ticks played a tick ago.
    last_ticks: f32,
    /// Ticks since the clip started, whether it was played or not.
    elapsed: f32,
    blend_ticks: u32,
    /// Whether the clip stays on its first frame until the previous pose has left.
    waits: bool,
    /// Whether the root of the clip moves the unit.
    pub moves_unit: bool,
    /// Whether the root of the clip moves the model, the unit staying where it is.
    pub moves_model: bool,
    /// How the legs that play the clip meet the ground.
    planting: FootPlanting,
    /// Whether the clip keeps the head turned as it is, for the legs that play it.
    holds_head: bool,
    /// Whether left and right are swapped in what comes next, unless the next clip chooses its side.
    pub is_mirrored: bool,
    /// Turn of the upper body the unit was last shown with, in degrees to the left.
    pub(crate) shown_torso_turn: f32,
}

impl AnimationState {
    /// Leaves the current pose for a clip, which shows its first frame until the next tick.
    ///
    /// A clip that goes on from the previous one starts a tick further than what was last shown.
    pub fn start(&mut self, name: ImmutableString, clip: &ProfileClip) {
        let definition = &clip.definition;
        let next_frame = || self.frame() + self.speed();
        let frame = definition.start_frame.unwrap_or_else(next_frame);
        self.is_mirrored = definition.mirror.after(self.is_mirrored);
        self.previous = self.leave(definition.keeps_previous);
        self.current = Some(AnimationMoment {
            clip: name,
            frame,
            is_mirrored: self.is_mirrored,
            torso_turn: None,
        });
        self.length = clip.animation.length;
        self.loop_frame = definition.loop_frame;
        self.speed = definition.speed.or(self.speed);
        self.moves_unit = definition.moves_unit;
        self.moves_model = definition.moves_model;
        self.planting.clone_from(&definition.planting);
        self.holds_head = definition.holds_head;
        self.has_played = false;
        self.has_looped = false;
        self.is_looping = false;
        self.ticks = 0.0;
        self.last_frame = frame;
        self.last_ticks = 0.0;
        self.elapsed = 0.0;
        self.blend_ticks = definition.blend_ticks;
        self.waits = definition.waits;
    }

    /// Chooses the side the current clip goes on with.
    pub(crate) const fn mirror(&mut self, mirror: ClipMirror) {
        self.is_mirrored = mirror.after(self.is_mirrored);
        self.follow_side();
    }

    /// Shows the current clip on the side chosen last.
    const fn follow_side(&mut self) {
        if let Some(current) = &mut self.current {
            current.is_mirrored = self.is_mirrored;
        }
    }

    /// The current clip once another one takes its place, which `goes_on` tells to play until its pose has left.
    ///
    /// A clip that no longer plays leaves the pose it was last shown in, with what remained in it of the clips before.
    /// Before its first clip, a unit that has become another borg still leaves the pose of the one it was.
    fn leave(&mut self, goes_on: bool) -> Vec<LeftClip> {
        let share = self.leaving().map_or(0.0, |(_, share)| share);
        let mut before = std::mem::take(&mut self.previous);
        let Some(moment) = self.current.take() else {
            return before;
        };
        if let Some(last) = before.first_mut() {
            last.share = share;
            last.goes_on = false;
            last.moment.torso_turn.get_or_insert(self.shown_torso_turn);
        }
        let mut shown = if goes_on { 0.0 } else { 1.0 };
        before.retain(|left| {
            shown *= left.share;
            shown >= LEAST_SHARE
        });
        let torso_turn = (!goes_on).then_some(self.shown_torso_turn);
        let current = LeftClip {
            moment: AnimationMoment { torso_turn, ..moment },
            length: self.length,
            loop_frame: self.loop_frame,
            goes_on,
            pose: None,
            share: 1.0,
        };
        before.insert(0, current);
        before
    }

    /// What a unit that becomes another borg plays before its first clip, which leaves the pose of the borg it was.
    ///
    /// It still tells whether that borg was moved by its clip, whose speed the unit can keep.
    pub(crate) fn of_other_borg(&self, pose: AnimationClip) -> Self {
        let previous = self.current.clone().map(|moment| LeftClip {
            moment: AnimationMoment { frame: 0.0, ..moment },
            length: 0.0,
            loop_frame: None,
            goes_on: false,
            pose: Some(Arc::new(pose)),
            share: 1.0,
        });
        Self {
            previous: previous.into_iter().collect(),
            moves_unit: self.moves_unit,
            ..Self::default()
        }
    }

    /// The moments it leaves, the last one first, and the share of each that remains in the one after it.
    ///
    /// A moment comes with its pose when it is one of the borg the unit was before.
    pub(crate) fn moments_left(
        &self,
    ) -> impl Iterator<Item = (&AnimationMoment, Option<&AnimationClip>, f32)> {
        let last = self.leaving().map(|(_, share)| share);
        let previous = self.previous.iter().filter(move |_| last.is_some());
        previous.enumerate().map(move |(position, left)| {
            let share = last.filter(|_| position == 0).unwrap_or(left.share);
            (&left.moment, left.pose.as_deref(), share)
        })
    }

    /// Leaves the current pose for the one another animation plays.
    pub(crate) fn join(&mut self, other: &Self, blend_ticks: u32) {
        let previous = self.leave(false);
        *self = Self {
            previous,
            elapsed: 0.0,
            blend_ticks,
            ..other.clone()
        };
    }

    /// Ticks the previous pose takes to leave.
    #[must_use]
    pub const fn blend_ticks(&self) -> u32 {
        self.blend_ticks
    }

    /// Changes the time the previous pose takes to leave.
    pub(crate) const fn blend_for(&mut self, ticks: u32) {
        self.blend_ticks = ticks;
    }

    /// Puts the clip that has just started on another frame.
    pub(crate) fn go_to(&mut self, frame: f32) {
        let frame = frame.clamp(0.0, self.length);
        if let Some(current) = &mut self.current {
            current.frame = frame;
        }
        self.last_frame = frame;
    }

    /// Changes whether it stays on its first frame until the previous pose has left.
    pub(crate) const fn wait_for_blend(&mut self, waits: bool) {
        self.waits = waits;
    }

    /// Goes on with the moment another animation plays, while the previous pose goes on leaving.
    pub(crate) fn follow(&mut self, other: &Self, ticks: f32) {
        self.speed = other.speed;
        self.has_played = other.has_played;
        self.current.clone_from(&other.current);
        self.planting.clone_from(&other.planting);
        self.holds_head = other.holds_head;
        self.is_mirrored = other.is_mirrored;
        self.hold(ticks);
    }

    /// How much of the time of its clips passes in a tick, which everything that is timed with them follows.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.speed.unwrap_or(USUAL_SPEED)
    }

    /// Goes on at the usual speed, as another action starts.
    pub(crate) const fn forget_speed(&mut self) {
        self.speed = None;
    }

    /// Plays some ticks.
    ///
    /// The tick in which the previous pose has left belongs to it, even for a clip that did not wait.
    pub fn advance(&mut self, ticks: f32) {
        let ticks = ticks * self.speed();
        let was_blending = self.is_blending();
        self.pass(ticks);
        let played = if !was_blending {
            ticks
        } else if self.is_blending() {
            if self.waits { 0.0 } else { ticks }
        } else {
            self.elapsed - self.blend_ticks as f32
        };
        self.has_played |= !was_blending && played > 0.0;
        self.last_frame = self.frame();
        self.last_ticks = self.ticks;
        self.ticks += ticks;
        let Some(current) = &mut self.current else {
            return;
        };
        let (frame, looped) = reached(current.frame + played, self.length, self.loop_frame);
        current.frame = frame.max(0.0);
        self.is_looping = looped > 0.0;
        self.has_looped |= self.is_looping;
        self.passed_frames += looped;
    }

    /// Lets one tick pass on the same frame, while the previous pose goes on leaving.
    pub fn hold(&mut self, ticks: f32) {
        self.pass(ticks * self.speed());
    }

    /// Lets some of the time of its clips pass for the pose that leaves.
    fn pass(&mut self, ticks: f32) {
        self.is_looping = false;
        self.elapsed += ticks;
        self.follow_side();
        if let Some(left) = self.previous.first_mut().filter(|left| left.goes_on) {
            (left.moment.frame, _) = reached(left.moment.frame + ticks, left.length, left.loop_frame);
        }
    }

    /// The frame played, or 0 without any clip.
    #[must_use]
    pub fn frame(&self) -> f32 {
        self.current.as_ref().map_or(0.0, |moment| moment.frame)
    }

    /// The frame played as if the clips of the sequence were a single one that never loops, which the swings are timed with.
    pub(crate) fn unrolled_frame(&self) -> f32 {
        self.passed_frames + self.frame()
    }

    /// Forgets the clips of the sequence that is over.
    pub(crate) const fn forget_sequence(&mut self) {
        self.passed_frames = 0.0;
        self.has_clip = false;
    }

    /// Counts the whole clip that the next one of the same sequence takes the place of, wherever it has stopped.
    pub(crate) fn pass_clip(&mut self) {
        if std::mem::replace(&mut self.has_clip, true) {
            self.passed_frames += self.length;
        }
    }

    /// Length of the clip, in frames.
    #[must_use]
    pub const fn length(&self) -> f32 {
        self.length
    }

    /// Ticks played since the clip started.
    #[must_use]
    pub const fn ticks(&self) -> f32 {
        self.ticks
    }

    /// Whether the clip has just reached a moment, in frames when that `repeats` at each loop, else in ticks.
    ///
    /// The very beginning is only reached by the start of the clip.
    pub(crate) fn has_reached(&self, moment: f32, repeats: bool) -> bool {
        let (last, now) = if repeats {
            (self.last_frame, self.frame())
        } else {
            (self.last_ticks, self.ticks)
        };
        let now = if now < last { now + self.length } else { now };
        if moment > 0.0 {
            last < moment && moment <= now
        } else {
            now <= 0.0
        }
    }

    /// The moment played.
    #[must_use]
    pub const fn current(&self) -> Option<&AnimationMoment> {
        self.current.as_ref()
    }

    /// How the legs that play it meet the ground.
    pub(crate) const fn planting(&self) -> &FootPlanting {
        &self.planting
    }

    /// Whether it keeps the head turned as it is, when the legs play it.
    pub(crate) const fn holds_head(&self) -> bool {
        self.holds_head
    }

    /// The pose that is left, and the share of it that remains, from 1 to 0.
    #[must_use]
    pub fn leaving(&self) -> Option<(&AnimationMoment, f32)> {
        let previous = self.previous.first().filter(|_| self.is_blending())?;
        let blend_ticks = self.blend_ticks as f32;
        Some((
            &previous.moment,
            (blend_ticks - self.elapsed) / (blend_ticks + LAST_TICK),
        ))
    }

    /// Ticks the previous pose still takes to leave.
    #[must_use]
    pub const fn blend_left(&self) -> f32 {
        (self.blend_ticks as f32 - self.elapsed).max(0.0)
    }

    /// Whether the pose that is left counts for more than the new one.
    pub(super) fn is_mostly_left(&self) -> bool {
        self.leaving().is_some_and(|(_, share)| share > HALF)
    }

    /// Whether the clip has started in this tick.
    pub(super) const fn has_just_started(&self) -> bool {
        self.elapsed == 0.0
    }

    /// Whether the previous pose is still visible.
    #[must_use]
    pub const fn is_blending(&self) -> bool {
        self.blend_left() > 0.0
    }

    /// Whether the clip has reached its end, or has gone back at least once when it loops.
    #[must_use]
    pub fn has_reached_end(&self) -> bool {
        self.has_looped || self.is_finished()
    }

    /// Whether the clip has reached its end, which a clip that loops never does.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.loop_frame.is_none()
            && self
                .current
                .as_ref()
                .is_none_or(|current| self.has_played && current.frame >= self.length)
    }
}

/// The frame a clip shows once it has gone up to a frame, and the frames of the loop that is over, if one is.
fn reached(frame: f32, length: f32, loop_frame: Option<f32>) -> (f32, f32) {
    if frame < length {
        return (frame, 0.0);
    }
    match loop_frame {
        Some(start) if start < length => {
            let loop_length = length - start;
            (start + (frame - length).rem_euclid(loop_length), loop_length)
        }
        _ => (length, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use capsule_content::definition::borg::ClipDefinition;
    use capsule_model::animation::AnimationClip;

    use super::*;

    fn clip(start_frame: Option<f32>, loop_frame: Option<f32>) -> ProfileClip {
        ProfileClip {
            definition: ClipDefinition {
                file: None,
                name: None,
                group: 0,
                index: 0,
                mirror: ClipMirror::Kept,
                turned: None,
                start_frame,
                loop_frame,
                blend_ticks: 0,
                waits: false,
                keeps_previous: false,
                speed: None,
                scale: 1.0,
                moves_unit: false,
                moves_model: false,
                planting: FootPlanting::Release,
                holds_head: false,
                parts: BTreeMap::new(),
                sounds: Vec::new(),
            },
            animation: Arc::new(AnimationClip {
                length: 4.0,
                tracks: BTreeMap::new(),
            }),
            turned: None,
        }
    }

    /// The same clip, coming in 2 ticks.
    fn blended(clip: ProfileClip, waits: bool) -> ProfileClip {
        let definition = ClipDefinition {
            blend_ticks: 2,
            waits,
            ..clip.definition
        };
        ProfileClip { definition, ..clip }
    }

    #[test]
    fn a_clip_stops_on_its_last_frame() {
        let mut state = AnimationState::default();
        state.start("jump".into(), &clip(Some(0.0), None));
        (0..3).for_each(|_| state.advance(1.0));
        assert!(!state.is_finished());
        (0..5).for_each(|_| state.advance(1.0));
        assert_eq!(state.frame(), 4.0);
        assert!(state.is_finished());
    }

    #[test]
    fn a_clip_only_ends_once_the_previous_pose_had_left_before_the_tick() {
        let mut state = AnimationState::default();
        state.start("aim".into(), &clip(Some(0.0), None));
        let clip = clip(Some(2.0), None);
        let definition = ClipDefinition {
            blend_ticks: 5,
            ..clip.definition
        };
        state.start("lower".into(), &ProfileClip { definition, ..clip });
        (0..5).for_each(|_| state.advance(1.0));
        assert_eq!(
            (state.frame(), state.is_blending(), state.is_finished()),
            (4.0, false, false)
        );
        state.advance(1.0);
        assert!(state.is_finished());
    }

    #[test]
    fn a_looping_clip_goes_back_and_never_finishes() {
        let mut state = AnimationState::default();
        state.start("run".into(), &clip(Some(0.0), Some(1.0)));
        (0..5).for_each(|_| state.advance(1.0));
        assert_eq!((state.frame(), state.unrolled_frame()), (2.0, 5.0));
        assert!(!state.is_looping);
        (0..2).for_each(|_| state.advance(1.0));
        assert!(state.is_looping);
        assert!(!state.is_finished() && state.has_reached_end());
    }

    #[test]
    fn the_clips_of_a_sequence_follow_each_other_in_its_time() {
        let mut state = AnimationState::default();
        let clip = clip(Some(1.0), None);
        let mut times = Vec::new();
        for _ in 0..3 {
            state.pass_clip();
            state.start("slash".into(), &clip);
            state.advance(1.0);
            times.push(state.unrolled_frame());
        }
        assert_eq!(times, [2.0, 6.0, 10.0]);
        state.forget_sequence();
        state.pass_clip();
        assert_eq!(state.unrolled_frame(), 2.0);
    }

    #[test]
    fn a_slowed_clip_lasts_longer() {
        let mut state = AnimationState::default();
        state.start("slash".into(), &clip(Some(0.0), None));
        (0..4).for_each(|_| state.advance(0.25));
        assert_eq!((state.frame(), state.ticks()), (1.0, 1.0));
    }

    #[test]
    fn a_moment_is_reached_once_for_each_loop_or_for_each_start() {
        let mut state = AnimationState::default();
        state.start("run".into(), &clip(Some(0.0), Some(0.0)));
        assert!(state.has_reached(0.0, false) && state.has_reached(0.0, true));
        let mut ticks = (Vec::new(), Vec::new());
        for tick in 1..=9 {
            state.advance(1.0);
            if state.has_reached(2.0, true) {
                ticks.0.push(tick);
            }
            if state.has_reached(2.0, false) {
                ticks.1.push(tick);
            }
            assert!(!state.has_reached(0.0, false));
        }
        assert_eq!(ticks, (vec![2, 6], vec![2]));
    }

    /// Frames shown and shares of the previous pose in the first ticks of a clip that takes 2 ticks to come.
    fn first_ticks(waits: bool) -> Vec<(f32, Option<f32>)> {
        let clip = blended(clip(Some(1.0), None), waits);
        let mut state = AnimationState::default();
        state.start("stop".into(), &clip);
        state.start("walk".into(), &clip);
        let show = |state: &AnimationState| (state.frame(), state.leaving().map(|(_, share)| share));
        let start = show(&state);
        let ticks = (0..4).map(|_| {
            state.advance(1.0);
            show(&state)
        });
        std::iter::once(start).chain(ticks).collect()
    }

    #[test]
    fn a_clip_that_waits_stands_on_its_first_frame_while_the_previous_pose_leaves() {
        let (all, half) = (Some(2.0 / 3.0), Some(1.0 / 3.0));
        assert_eq!(
            first_ticks(true),
            [(1.0, all), (1.0, half), (1.0, None), (2.0, None), (3.0, None)]
        );
    }

    #[test]
    fn another_clip_only_stops_in_the_tick_the_previous_pose_is_gone() {
        let (all, half) = (Some(2.0 / 3.0), Some(1.0 / 3.0));
        assert_eq!(
            first_ticks(false),
            [(1.0, all), (2.0, half), (2.0, None), (3.0, None), (4.0, None)]
        );
    }

    #[test]
    fn the_previous_clip_can_go_on_until_its_pose_has_left() {
        let frames = |keeps_previous| {
            let mut state = AnimationState::default();
            state.start("run".into(), &clip(Some(0.0), Some(1.0)));
            (0..3).for_each(|_| state.advance(1.0));
            let clip = blended(clip(Some(0.0), None), true);
            let definition = ClipDefinition {
                keeps_previous,
                ..clip.definition
            };
            state.start("stop".into(), &ProfileClip { definition, ..clip });
            [0, 1].map(|_| {
                let left = state.leaving().map(|(moment, _)| moment.frame);
                state.advance(1.0);
                left
            })
        };
        assert_eq!(frames(false), [Some(3.0), Some(3.0)]);
        assert_eq!(frames(true), [Some(3.0), Some(1.0)]);
    }

    #[test]
    fn a_pose_keeps_the_turn_of_the_upper_body_it_was_shown_with_unless_its_clip_goes_on() {
        let turn_left = |keeps_previous| {
            let clip = blended(clip(Some(0.0), None), false);
            let definition = ClipDefinition {
                keeps_previous,
                ..clip.definition
            };
            let mut state = AnimationState::default();
            let clip = ProfileClip { definition, ..clip };
            state.start("shot".into(), &clip);
            state.shown_torso_turn = 45.0;
            state.start("stand".into(), &clip);
            state.shown_torso_turn = 0.0;
            assert_eq!(state.current().and_then(|moment| moment.torso_turn), None);
            state.leaving().and_then(|(moment, _)| moment.torso_turn)
        };
        assert_eq!([false, true].map(turn_left), [Some(45.0), None]);
    }

    #[test]
    fn a_pose_left_before_it_had_come_keeps_what_remained_of_the_one_before() {
        let mut state = AnimationState::default();
        let clip = blended(clip(Some(0.0), None), false);
        for name in ["run", "jump", "fall"] {
            state.start(name.into(), &clip);
            state.advance(1.0);
        }
        let shares = |state: &AnimationState| {
            let left = state.moments_left();
            left.map(|(moment, _, share)| (moment.clip.to_string(), share))
                .collect::<Vec<_>>()
        };
        let share = 1.0 / 3.0;
        assert_eq!(
            shares(&state),
            [("jump".to_owned(), share), ("run".to_owned(), share)]
        );
        state.advance(1.0);
        assert_eq!(shares(&state), []);
        for _ in 0..10 {
            state.start("run".into(), &clip);
            state.advance(1.0);
        }
        assert_eq!(shares(&state).len(), 7);
    }

    /// The side of the current clip, and the one of the pose it leaves.
    fn sides(state: &AnimationState) -> (bool, Option<bool>) {
        let leaving = state.leaving().map(|(moment, _)| moment.is_mirrored);
        (state.current().is_some_and(|moment| moment.is_mirrored), leaving)
    }

    #[test]
    fn a_clip_can_choose_its_side() {
        let on = |mirror| {
            let clip = blended(clip(Some(0.0), None), false);
            ProfileClip {
                definition: ClipDefinition {
                    mirror,
                    ..clip.definition
                },
                ..clip
            }
        };
        let mut state = AnimationState::default();
        state.start("dash".into(), &on(ClipMirror::Mirrored));
        state.start("shot".into(), &on(ClipMirror::Kept));
        assert_eq!(sides(&state), (true, Some(true)));
        state.start("idle".into(), &on(ClipMirror::Plain));
        assert_eq!(sides(&state), (false, Some(true)));
    }

    #[test]
    fn a_side_chosen_from_outside_shows_with_the_next_clip_or_the_next_tick() {
        let clip = blended(clip(Some(0.0), None), false);
        let mut state = AnimationState::default();
        state.start("run".into(), &clip);
        state.is_mirrored = true;
        assert_eq!(sides(&state), (false, None));
        let mut waiting = state.clone();
        waiting.advance(1.0);
        assert_eq!(sides(&waiting), (true, None));
        state.start("stop".into(), &clip);
        assert_eq!(sides(&state), (true, Some(false)));
    }

    #[test]
    fn a_clip_can_go_on_from_the_current_one() {
        let mut state = AnimationState::default();
        state.start("walk".into(), &clip(Some(0.0), Some(0.0)));
        (0..3).for_each(|_| state.advance(1.0));
        state.start("run".into(), &blended(clip(None, Some(0.0)), false));
        assert_eq!(state.frame(), 4.0);
        let (leaving, share) = state.leaving().expect("a pose to leave");
        assert_eq!(
            (leaving.clip.as_str(), leaving.frame, share),
            ("walk", 3.0, 2.0 / 3.0)
        );
        (0..2).for_each(|_| state.advance(1.0));
        assert!(!state.is_blending() && state.leaving().is_none());
    }
}
