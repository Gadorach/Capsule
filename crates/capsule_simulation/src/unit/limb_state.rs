use rhai::ImmutableString;

use super::{AnimationState, SequenceState, StepFate, UnitProfile};

/// What some limbs play alone, like the legs or the wings, while the action of the whole body moves the rest of it.
#[derive(Debug, Clone, PartialEq)]
pub struct LimbState {
    /// What they play, and the pose they leave.
    pub animation: AnimationState,
    /// Where they are in a sequence.
    pub(crate) sequence: SequenceState,
    /// Whether they come back to what the rest of the body plays.
    is_returning: bool,
}

impl LimbState {
    /// Limbs that leave the pose of the whole body.
    pub(crate) const fn new(animation: AnimationState, sequence: SequenceState) -> Self {
        Self {
            animation,
            sequence,
            is_returning: false,
        }
    }

    /// Starts a clip the borg has on its own, or the sequence of its name.
    pub(crate) fn start(&mut self, name: ImmutableString, profile: &UnitProfile) {
        self.is_returning = false;
        if let Some(clip) = profile.clips.get(name.as_str()) {
            self.animation.start(name, clip);
            self.sequence = self.sequence.followed_by(None, profile);
        } else {
            self.sequence = self.sequence.followed_by(Some(name), profile);
            self.start_step(profile, 0);
        }
    }

    /// The sequence they follow, unless they come back to what the rest of the body plays.
    pub(crate) fn own_sequence(&self) -> Option<&SequenceState> {
        (!self.is_returning).then_some(&self.sequence)
    }

    /// Goes on with what they play, without the rest of the body from now on.
    pub(crate) const fn go_on(&mut self) {
        self.is_returning = false;
    }

    /// Comes back to what the rest of the body has just started.
    pub(crate) fn come_back(&mut self, body: &AnimationState) {
        self.animation.join(body, body.blend_ticks());
        self.is_returning = true;
    }

    /// Plays some ticks, and gives whether they still have a pose of their own.
    pub(crate) fn advance(&mut self, profile: &UnitProfile, body: &AnimationState, ticks: f32) -> bool {
        if self.is_returning {
            self.animation.follow(body, ticks);
            return self.animation.is_blending();
        }
        self.sequence.step_ticks += ticks * self.animation.speed();
        let stays = match self.sequence.follow(profile, &self.animation) {
            StepFate::Plays => false,
            StepFate::Holds | StepFate::Over => true,
            StepFate::Ends => self.leave_step(profile),
        };
        if !stays {
            self.animation.advance(ticks);
        }
        true
    }

    /// Lets its clip go on for a part of a tick, unless it follows the one of the body.
    pub(crate) fn creep(&mut self, ticks: f32) {
        if !self.is_returning {
            self.animation.advance(ticks);
        }
    }

    /// Goes to the next step of the sequence, and gives whether the clip stays where it is in this tick.
    fn leave_step(&mut self, profile: &UnitProfile) -> bool {
        let name = self.sequence.name.as_deref();
        let Some(sequence) = name.and_then(|name| profile.sequences.get(name)) else {
            return false;
        };
        let next = self.sequence.next_step(&sequence.definition);
        next.is_none_or(|next| self.start_step(profile, next))
    }

    /// Starts the clip of a step, and gives whether it stays on its first frame until the next tick.
    ///
    /// The rest of what a step says is for the whole body.
    fn start_step(&mut self, profile: &UnitProfile, index: usize) -> bool {
        let name = self.sequence.name.as_deref();
        let Some(sequence) = name.and_then(|name| profile.sequences.get(name)) else {
            return false;
        };
        let Some(step) = sequence.definition.steps.get(index) else {
            return false;
        };
        self.sequence.start_step(index, step);
        let clip = profile.step_clip(sequence, index);
        let waits = clip
            .as_ref()
            .is_some_and(|(_, clip)| !clip.definition.plays_at_once());
        if let Some((name, clip)) = clip {
            self.animation.start(name, clip);
        }
        self.animation.mirror(step.mirror);
        waits
    }
}
