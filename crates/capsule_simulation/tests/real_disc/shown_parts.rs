//! What every borg shows in its hands and on its body in everything it plays, against what the disc says step by step.

use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::part::{PartDefinition, ShownPart};
use capsule_content::definition::borg::sequence::{SequenceDefinition, SequenceStep, StepLength};
use capsule_simulation::battle::{BattleRules, ShownBorg};
use capsule_simulation::unit::{PartState, ProfileSequence, UnitProfile, UnitState};
use glam::Affine3A;
use rayon::prelude::*;

use crate::support::{Spawner, libraries, rules_of, tried_borgs};

/// Ticks a sequence is looked at when a step never ends, and ticks one that does can take.
const SHORTEST: usize = 40;
const LONGEST: usize = 600;
/// Times a sequence that goes back to an earlier step does it before the next one is looked at.
const ROUNDS: usize = 2;
/// Sizes that differ by less are the same.
const PRECISION: f32 = 1e-4;

/// What the steps a borg has played say, read apart from the game.
struct Told<'a> {
    borg: &'a BorgDefinition,
    sequence: &'a SequenceDefinition,
    step: Option<usize>,
    weapon: u32,
    equipment: u32,
    /// What the hands show when it is not the usual thing.
    hands: BTreeMap<String, ShownPart>,
    /// The same before the current clip.
    left_hands: BTreeMap<String, ShownPart>,
    /// What the step that has just started its clip names itself.
    named_hands: BTreeMap<String, ShownPart>,
    /// Ticks since the clip has started, and those it takes to leave the previous pose.
    ticks: f32,
    blend_ticks: f32,
    /// Size of each part that is not always there.
    sizes: BTreeMap<&'a str, f32>,
}

impl<'a> Told<'a> {
    fn new(borg: &'a BorgDefinition, sequence: &'a SequenceDefinition) -> Self {
        let drawn = |part: &PartDefinition| part.drawn.as_ref().map(|drawn| drawn.first_size());
        let parts = borg.parts.iter();
        Self {
            borg,
            sequence,
            step: None,
            weapon: 0,
            equipment: 0,
            hands: BTreeMap::new(),
            left_hands: BTreeMap::new(),
            named_hands: BTreeMap::new(),
            ticks: 0.0,
            blend_ticks: 0.0,
            sizes: parts
                .filter_map(|(name, part)| Some((name.as_str(), drawn(part)?)))
                .collect(),
        }
    }

    /// Goes on with another sequence, from its start.
    fn play(&mut self, sequence: &'a SequenceDefinition) {
        self.sequence = sequence;
        self.step = None;
    }

    /// Lets a tick pass, in which the steps go from the last one to where a unit is.
    ///
    /// The pose before leaves as fast as the clips play.
    fn follow(&mut self, state: &UnitState) {
        self.ticks += state.body.animation.speed();
        self.named_hands.clear();
        while self.step != Some(state.body.sequence.step) {
            let next = self.step.map_or(0, |step| step + 1);
            let next = if next < self.sequence.steps.len() {
                next
            } else {
                self.sequence
                    .repeats_from
                    .expect("a step that comes after the last one")
            };
            self.step = Some(next);
            self.read(&self.sequence.steps[next], state.body.animation.speed());
        }
        // A routine of the borg can choose what it holds.
        if self.borg.extra.contains_key("kept_weapon") {
            self.weapon = state.body.sequence.weapon;
        }
        for (name, size) in &mut self.sizes {
            let drawn = self.borg.parts[*name]
                .drawn
                .as_ref()
                .expect("a part that is drawn");
            *size = drawn.next_size(*size, self.weapon);
        }
    }

    fn read(&mut self, step: &SequenceStep, speed: f32) {
        self.weapon = step.weapon.unwrap_or(self.weapon);
        self.equipment = step.equipment.unwrap_or(self.equipment);
        if let Some(clip) = &step.clip {
            self.left_hands = std::mem::replace(&mut self.hands, clip.parts.clone());
            self.blend_ticks = clip.blend_ticks as f32;
            // A clip that plays at once has gone on for a tick when it is first seen.
            if clip.plays_at_once() {
                self.ticks = speed;
            } else {
                self.ticks = 0.0;
                self.named_hands.clone_from(&step.parts);
            }
        }
        self.hands.extend(step.parts.clone());
    }

    /// What a hand shows, which is what it showed before as long as the previous pose counts for more than the new one.
    fn hand(&self, name: &str) -> ShownPart {
        let hands = if (self.ticks + 1.0) / (self.blend_ticks + 1.0) < 0.5 {
            &self.left_hands
        } else {
            &self.hands
        };
        let usual = ShownPart::Part(self.borg.parts[name].part);
        let hand = self.named_hands.get(name).or_else(|| hands.get(name));
        hand.copied().unwrap_or(usual)
    }

    /// The differences between what the steps say and what a borg shows.
    fn differences(&self, shown: &ShownBorg) -> Vec<String> {
        let state = shown.unit().state();
        let mut differences = Vec::new();
        let sequence = &state.body.sequence;
        if sequence.weapon != self.weapon {
            differences.push(format!("weapon {} instead of {}", sequence.weapon, self.weapon));
        }
        if sequence.equipment != self.equipment {
            differences.push(format!(
                "equipment {} instead of {}",
                sequence.equipment, self.equipment
            ));
        }
        let mut expected = Vec::new();
        // A routine of the borg can move a part, change it or take it away, and it can be thrown.
        let mut possible = Vec::new();
        for (name, part) in &self.borg.parts {
            let is_drawn = self.sizes.get(name.as_str()).is_none_or(|size| *size > PRECISION);
            let shown = match self.hand(name) {
                ShownPart::Part(shown) => Some(shown),
                ShownPart::Nothing(_) => None,
            };
            let change = state.part_changes.get(name);
            let is_lost = state.parts.get(name).is_some_and(PartState::is_missing);
            if change.is_some() || is_lost || !part.bearer.is_unit() {
                possible.extend(
                    [shown, change.and_then(|change| change.part)]
                        .into_iter()
                        .flatten(),
                );
            } else if let Some(shown) = shown.filter(|_| is_drawn) {
                expected.push((name, shown));
            }
        }
        let copies = shown.pose().pose.copies().iter().map(|copy| copy.part);
        let held: Vec<_> = shown.pose().held_parts.iter().copied().chain(copies).collect();
        for (name, part) in &expected {
            if !held.contains(part) {
                differences.push(format!("{name} does not show {part}"));
            }
        }
        for part in held {
            if !possible.contains(&part) && !expected.iter().any(|(_, shown)| *shown == part) {
                differences.push(format!("{part} is shown and nothing holds it"));
            }
        }
        differences
    }
}

fn has_all_clips(profile: &UnitProfile, sequence: &ProfileSequence) -> bool {
    let mut clips = sequence.clips.iter().flatten();
    clips.all(|clip| profile.clips.contains_key(clip.as_str()))
}

/// The differences in all that a borg plays, each sequence starting where the previous one has left it.
fn gaps(rules: &Arc<BattleRules>, profile: &Arc<UnitProfile>) -> Vec<String> {
    let mut gaps = Vec::new();
    let borg = &profile.borg;
    let Some((first, sequence)) = profile.sequences.first_key_value() else {
        return gaps;
    };
    let mut shown = ShownBorg::new(
        Arc::clone(rules),
        Arc::clone(profile),
        &borg.default_colour,
        first,
    )
    .expect("a borg of the disc");
    let mut told = Told::new(borg, &sequence.definition);
    told.follow(shown.unit().state());
    let sequences = profile.sequences.iter();
    // The borgs share tables of sequences, and never play those whose clips they lack.
    for (name, sequence) in sequences.filter(|(_, sequence)| has_all_clips(profile, sequence)) {
        shown.play(name).expect("no script fails");
        told.play(&sequence.definition);
        let mut rounds = 0;
        for tick in 0..LONGEST {
            told.follow(shown.unit().state());
            for difference in told.differences(&shown) {
                gaps.push(format!("{} {name} tick {tick}: {difference}", profile.id));
            }
            let state = &shown.unit().state().body.sequence;
            rounds += usize::from(state.has_repeated);
            let stays = sequence.definition.steps[state.step].lasts == StepLength::Forever;
            if state.is_finished || rounds == ROUNDS || stays && tick >= SHORTEST {
                break;
            }
            shown.advance(Affine3A::IDENTITY).expect("no script fails");
        }
    }
    gaps
}

#[test]
fn every_borg_shows_in_everything_it_plays_what_the_steps_say() {
    for library in libraries() {
        let rules = rules_of(library);
        let borgs = tried_borgs(library);
        let gaps = borgs.par_iter().flat_map_iter(|(id, _)| {
            let profile = Spawner::new(library).profile(id);
            gaps(&rules, &profile)
        });
        let gaps: Vec<_> = gaps.collect();
        assert!(gaps.is_empty(), "{} gaps\n{}", gaps.len(), gaps.join("\n"));
    }
}
