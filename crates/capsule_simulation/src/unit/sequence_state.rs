use std::collections::BTreeMap;

use capsule_content::definition::borg::part::ShownPart;
use capsule_content::definition::borg::sequence::{SequenceDefinition, SequenceStep, StepLength};
use capsule_content::definition::common::DefinitionId;
use rhai::{INT, ImmutableString};

use super::{AnimationState, FeetState, StepFate, UnitProfile};

/// Where a unit is in a sequence, and what the steps already played said.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SequenceState {
    /// Name of the sequence, or nothing when the unit plays a clip on its own.
    pub name: Option<ImmutableString>,
    /// Position of the current step.
    pub step: usize,
    /// Ticks since the step started, a slowed one being a share of a tick.
    pub step_ticks: f32,
    /// Whether the last step is over, or the clip that is played on its own.
    pub is_finished: bool,
    /// Whether it had already finished when the last tick started, which is when an action that only waits for its end stops.
    pub is_over: bool,
    /// Whether it went back to an earlier step in the last tick.
    pub has_repeated: bool,
    /// Number the actions wait for.
    pub mark: INT,
    /// Second number the actions wait for.
    pub link: INT,
    /// Weapon the unit holds, 0 being none.
    pub weapon: u32,
    /// What the equipment of the unit does, 0 being nothing.
    pub equipment: u32,
    /// Share of the way to the target the unit covers.
    pub drive: f32,
    /// Whether the unit keeps turning to its target.
    pub aims: bool,
    /// Whether its whole body tilts up or down to its target.
    pub tilts: bool,
    /// Whether the unit counts as being in the air, once a step has said it.
    pub airborne: Option<bool>,
    /// Whether what the unit starts is what it starts in a boost, once a step has said it.
    pub boosts: Option<bool>,
    /// Numbers of what the steps already started ask the actions for.
    pub signals: Vec<INT>,
    /// What the unit goes on showing because the steps already started ask for it.
    pub sights: Vec<DefinitionId>,
    /// Part of the model each held part shows.
    pub parts: BTreeMap<String, ShownPart>,
    /// What the steps say of the height of its feet in the air.
    pub feet: FeetState,
}

impl SequenceState {
    /// The start of another sequence, or of a clip the unit plays on its own when it has no name.
    ///
    /// It is over at once when the borg lacks it, so that no action waits for its end.
    /// The weapon and the equipment stay as they are until a step says otherwise.
    pub(super) fn followed_by(&self, name: Option<ImmutableString>, profile: &UnitProfile) -> Self {
        let is_lacking = |name: &ImmutableString| !profile.sequences.contains_key(name.as_str());
        Self {
            is_finished: name.as_ref().is_some_and(is_lacking),
            name,
            weapon: self.weapon,
            equipment: self.equipment,
            ..Self::default()
        }
    }

    /// What the current step does in the tick that starts, `animation` being what it plays.
    pub(super) fn follow(&mut self, profile: &UnitProfile, animation: &AnimationState) -> StepFate {
        self.is_over = self.is_finished;
        let Some(name) = self.name.as_deref() else {
            self.is_finished |= animation.has_reached_end();
            return StepFate::Plays;
        };
        let sequence = profile.sequences.get(name);
        let Some(step) = sequence.and_then(|sequence| sequence.definition.steps.get(self.step)) else {
            return StepFate::Plays;
        };
        if self.is_finished {
            StepFate::Over
        } else if self.is_step_over(step.lasts, animation) {
            self.is_finished = step.waits;
            if step.waits {
                StepFate::Holds
            } else {
                StepFate::Ends
            }
        } else if matches!(step.lasts, StepLength::Ticks(_)) {
            StepFate::Holds
        } else {
            StepFate::Plays
        }
    }

    /// How far the unit is to go in the step that comes, when the current one is over.
    pub(super) fn held_drive(&self, profile: &UnitProfile, animation: &AnimationState) -> Option<f32> {
        let sequence = profile.sequences.get(self.name.as_deref()?)?;
        let steps = &sequence.definition.steps;
        let step = steps.get(self.step)?;
        let is_over = !self.is_finished && !step.waits && self.is_step_over(step.lasts, animation);
        steps.get(self.step + 1).filter(|_| is_over)?.drive
    }

    /// The step that comes after the current one, unless the sequence is over with it.
    pub(super) fn next_step(&mut self, sequence: &SequenceDefinition) -> Option<usize> {
        let next = self.step + 1;
        if next < sequence.steps.len() {
            return Some(next);
        }
        self.has_repeated = sequence.repeats_from.is_some();
        self.is_finished = !self.has_repeated;
        sequence.repeats_from
    }

    /// Goes to a step.
    pub(super) fn start_step(&mut self, index: usize, step: &SequenceStep) {
        self.step = index;
        self.is_finished = false;
        self.is_over = false;
        self.read(step);
    }

    /// Follows what a step says, the rest staying as it is.
    fn read(&mut self, step: &SequenceStep) {
        self.step_ticks = 0.0;
        self.has_repeated |= step.repeats;
        self.mark = step.mark.map_or(self.mark, INT::from);
        self.link = step.link.map_or(self.link, INT::from);
        self.weapon = step.weapon.unwrap_or(self.weapon);
        self.equipment = step.equipment.unwrap_or(self.equipment);
        self.drive = step.drive.unwrap_or(self.drive);
        self.aims = step.aims.unwrap_or(self.aims);
        self.tilts = step.tilts.unwrap_or(self.tilts);
        self.airborne = step.airborne.or(self.airborne);
        self.boosts = step.boosts.or(self.boosts);
        self.signals.extend(step.signals.iter().copied().map(INT::from));
        self.sights.retain(|sight| !step.stops_sights.contains(sight));
        self.sights.extend(step.starts_sights.iter().cloned());
        // Each clip brings its own hands and its own feet, or the usual ones.
        if step.clip.is_some() {
            self.parts.clear();
            self.feet = FeetState::default();
        }
        if let Some(height) = step.feet {
            self.feet.follow(height);
        }
        let parts = step.parts.iter();
        self.parts.extend(parts.map(|(name, part)| (name.clone(), *part)));
    }

    /// Whether the current step is over.
    fn is_step_over(&self, length: StepLength, animation: &AnimationState) -> bool {
        let frame = animation.frame();
        let end = animation.length();
        match length {
            StepLength::Clip => animation.has_reached_end(),
            StepLength::Forever => false,
            StepLength::Frame(limit) => frame >= limit,
            StepLength::FramesBeforeEnd(count) => frame >= end - count,
            StepLength::Share(share) => frame >= end * share,
            StepLength::ClipTicks(ticks) => animation.ticks() >= ticks,
            StepLength::Ticks(ticks) => self.step_ticks >= ticks,
        }
    }
}
