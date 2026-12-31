use std::collections::BTreeMap;
use std::iter::repeat_n;

use capsule_disc::bytes::OutOfBounds;

use super::BorgKind;
use super::asked_call::AskedCall;
use super::imported_clip::ImportedClip;
use super::imported_hands::ImportedHands;
use super::imported_sequence::ImportedSequence;
use super::imported_step::{ImportedStep, ShotCall};
use super::launch_binding::LaunchBinding;
use super::movement_call::MovementCall;
use super::part_table::ImportedPart;
use super::scene_binding::SceneBinding;
use super::script_table::ScriptTable;
use super::sequence_names::{sequence_name, swing_name};
use super::sight_binding::SightBinding;
use super::trail::TrailCall;
use super::unit_sounds::{CallSound, HeardCall, ScriptCall};
use crate::asset::AssetReference;
use crate::definition::borg::part::ShownPart;
use crate::definition::borg::sequence::{CameraCue, SequenceCall, SequenceDefinition, SequenceStep};
use crate::definition::borg::{ClipDefinition, ClipPlace, TurnedClips};
use crate::definition::common::DefinitionId;

/// The way to the target is stored in sixteenths.
const DRIVE_UNIT: f32 = 1.0 / 16.0;

/// Writes the clips and the sequences of a borg as definitions.
pub(super) struct ClipWriter<'a> {
    pub(super) parts: &'a [ImportedPart],
    /// Animation file every borg can play.
    pub(super) common_animations: &'a AssetReference,
    /// What can cut an attack short, in the order of the bits of the disc.
    pub(super) cancels: &'a [String],
    /// The groups of shots the scripts ask the camera for, in the order of their numbers.
    pub(super) camera_shots: &'a [DefinitionId],
    /// What the scripts of the borg ask of its program that is heard.
    pub(super) heard_calls: &'a [HeardCall],
    /// Times that each sequence goes on past a last step, by its name.
    pub(super) continuations: &'a BTreeMap<String, u32>,
    /// What they launch, by its name in the borg.
    pub(super) launches: &'a BTreeMap<String, LaunchBinding>,
    /// What they show, by the names of the effects.
    pub(super) sights: &'a BTreeMap<DefinitionId, SightBinding>,
    /// What they ask for when the trails of the weapons start and end.
    pub(super) trails: &'a [TrailCall],
    /// The borg.
    pub(super) borg: BorgKind,
    /// What the scripts ask for when the clips start moving the unit and stop.
    pub(super) movements: &'a [MovementCall],
}

impl ClipWriter<'_> {
    /// Adds the sequences of the groups of `kinds`, named after their kind and their position.
    pub(super) fn add_sequences(
        &self,
        table: &ScriptTable,
        kinds: &BTreeMap<String, usize>,
        sequences: &mut BTreeMap<String, SequenceDefinition>,
    ) -> Result<(), OutOfBounds> {
        for (kind, &group) in kinds {
            sequences.extend(self.group_of(table, kind, group)?);
        }
        Ok(())
    }

    /// Adds the sequences of some scenes.
    ///
    /// Their clips have files of their own, and take the model to its place in the scene.
    pub(super) fn add_scenes(
        &self,
        table: &ScriptTable,
        scenes: &BTreeMap<String, SceneBinding>,
        sequences: &mut BTreeMap<String, SequenceDefinition>,
    ) -> Result<(), OutOfBounds> {
        for (name, scene) in scenes {
            let mut group = self.group_of(table, name, scene.group)?;
            let steps = group.values_mut().flat_map(|sequence| &mut sequence.steps);
            for clip in steps.filter_map(|step| step.clip.as_mut()) {
                clip.file.get_or_insert_with(|| scene.animations.clone());
                clip.moves_model = true;
            }
            sequences.append(&mut group);
        }
        Ok(())
    }

    /// The sequences of a group, named after their kind and their position.
    fn group_of(
        &self,
        table: &ScriptTable,
        kind: &str,
        group: usize,
    ) -> Result<BTreeMap<String, SequenceDefinition>, OutOfBounds> {
        let sequences = table.sequences(group)?.into_iter().enumerate();
        let named = sequences.map(|(position, sequence)| {
            let name = sequence_name(kind, position);
            let definition = match self.continuations.get(&name) {
                Some(&times) => self.sequence(&table.continued_sequence_at(group, position, times)?),
                None => self.sequence(&sequence),
            };
            Ok((name, definition))
        });
        named.collect()
    }

    pub(super) fn clip(&self, clip: &ImportedClip) -> ClipDefinition {
        ClipDefinition {
            file: clip.is_common.then(|| self.common_animations.clone()),
            name: None,
            group: clip.group,
            index: clip.index,
            mirror: clip.mirror,
            turned: clip.turned.map(|clips| {
                let [left, right] = clips.map(|(group, index)| ClipPlace {
                    name: None,
                    group,
                    index,
                });
                TurnedClips { left, right }
            }),
            start_frame: clip.start_frame,
            loop_frame: clip.loop_frame,
            blend_ticks: clip.blend_ticks,
            waits: clip.waits,
            keeps_previous: clip.keeps_previous,
            speed: clip.speed,
            scale: clip.scale,
            moves_unit: clip.moves_unit,
            moves_model: false,
            planting: clip.planting.clone(),
            holds_head: clip.holds_head,
            parts: self.unusual_hands(clip.hands),
            sounds: clip.sounds.clone(),
        }
    }

    pub(super) fn sequence(&self, sequence: &ImportedSequence) -> SequenceDefinition {
        let steps = sequence.steps.iter().map(|step| self.step(step));
        SequenceDefinition {
            steps: steps.collect(),
            repeats_from: sequence.repeats_from,
        }
    }

    fn step(&self, step: &ImportedStep) -> SequenceStep {
        let (ends_trails, starts_trails) = self.trails_of(step);
        let short_sights = self.sights.iter().filter(|(_, sight)| sight.until.is_empty());
        let movement = MovementCall::last(self.movements, self.borg, &step.calls);
        SequenceStep {
            clip: step.clip.as_ref().map(|clip| self.clip(clip)),
            mirror: step.mirror,
            side: step.side,
            swing: step.swing.map(swing_name),
            camera: step.camera.and_then(|call| self.camera_cue(call)),
            mark: step.mark.map(i32::from),
            link: step.link.map(i32::from),
            weapon: step.weapon.map(u32::from),
            equipment: step.equipment.map(u32::from),
            drive: step.drive.map(|drive| f32::from(drive) * DRIVE_UNIT),
            aims: step.aims,
            tilts: step.tilts,
            airborne: step.airborne,
            boosts: step.boosts,
            feet: step.feet,
            moves_unit: movement.map(|call| call.moves_unit),
            stops: movement.is_some_and(|call| call.stops),
            parts: step.hands.map(|hands| self.hands(hands)).unwrap_or_default(),
            treads: step.treads,
            fires: self.launches_of(step),
            shows: asked_by(
                &step.calls,
                short_sights.map(|(name, sight)| (name, sight.start())),
            ),
            starts_sights: self.sights_after(&step.calls, true),
            stops_sights: self.sights_after(&step.calls, false),
            sounds: self.heard_by(&step.calls, |sound| match sound {
                CallSound::Sound(sound) => Some(sound.clone()),
                CallSound::Restarts(_) => None,
            }),
            restarts: self.heard_by(&step.calls, |sound| match sound {
                CallSound::Sound(_) => None,
                CallSound::Restarts(name) => Some(name.clone()),
            }),
            starts_jets: jet_numbers(step.started_jets),
            stops_jets: jet_numbers(step.stopped_jets),
            ends_trails,
            starts_trails,
            signals: step.calls.iter().map(|call| call.number.into()).collect(),
            unanswered: self.unanswered(&step.calls),
            opens: self.cancel_names(step.opened_cancels),
            closes: self.cancel_names(step.closed_cancels),
            repeats: step.repeats,
            lasts: step.lasts,
            waits: step.waits,
        }
    }

    /// The sequence of a movement, whose scripts have their marks where those of the attacks say how the unit goes.
    pub(super) fn movement_sequence(&self, sequence: &ImportedSequence) -> SequenceDefinition {
        let mut definition = self.sequence(sequence);
        for (step, imported) in definition.steps.iter_mut().zip(&sequence.steps) {
            step.mark = imported.drive.map(i32::from);
            step.drive = None;
        }
        definition
    }

    fn launches_of(&self, step: &ImportedStep) -> Vec<String> {
        let launched = self.launches.iter();
        let launched = launched.flat_map(|(name, launch)| repeat_n(name, launch.count_in(step)));
        launched.cloned().collect()
    }

    /// Whether the trails of the weapons end when a step starts, and those that start then.
    fn trails_of(&self, step: &ImportedStep) -> (bool, Vec<String>) {
        let said = self.trails.iter().filter(|trail| trail.is_said_by(step));
        let called = step.calls.iter().flat_map(|call| {
            let trails = self.trails.iter();
            trails.filter(|trail| trail.answers(*call))
        });
        let mut ends = false;
        let mut starts = Vec::new();
        for trail in said.chain(called) {
            if trail.starts.is_empty() {
                ends = true;
                starts.clear();
            }
            starts.extend(trail.trails().map(|(name, ..)| name));
        }
        (ends, starts)
    }

    /// What a step asks for that nothing of the borg answers.
    fn unanswered(&self, calls: &[ScriptCall]) -> Vec<SequenceCall> {
        let is_answered = |call: ScriptCall| {
            self.launches.values().any(|launch| launch.is_called_by(call))
                || self.sights.values().any(|sight| sight.answers(call))
                || self.heard_calls.iter().any(|heard| heard.call == call)
                || self.trails.iter().any(|trail| trail.answers(call))
                || self
                    .movements
                    .iter()
                    .any(|movement| movement.answers(self.borg, call))
        };
        let unanswered = calls.iter().filter(|call| !is_answered(**call));
        let unanswered = unanswered.map(|call| SequenceCall {
            number: call.number.into(),
            value: call.value.into(),
        });
        unanswered.collect()
    }

    fn camera_cue(&self, call: ShotCall) -> Option<CameraCue> {
        let shots = self.camera_shots.get(call.group.checked_sub(1)?)?;
        Some(CameraCue {
            shots: shots.clone(),
            ticks: call.ticks.map(u32::from),
        })
    }

    /// What is heard for what a script asks for, when it is of the kind that `pick` keeps.
    fn heard_by<T>(&self, calls: &[ScriptCall], pick: impl Fn(&CallSound) -> Option<T>) -> Vec<T> {
        let heard = calls.iter().filter_map(|call| {
            let mut known = self.heard_calls.iter();
            known.find(|heard| heard.call == *call)
        });
        heard.filter_map(|heard| pick(&heard.sound)).collect()
    }

    fn cancel_names(&self, bits: u8) -> Vec<String> {
        let names = self.cancels.iter().enumerate();
        let named = names.filter(|(bit, _)| u32::from(bits) >> bit & 1 != 0);
        named.map(|(_, name)| name.clone()).collect()
    }

    /// The part of the model that each hand shows.
    fn hands(&self, shown: ImportedHands) -> BTreeMap<String, ShownPart> {
        let shown = self.parts.iter().filter_map(|part| {
            let hand = part.hand?;
            let shown = hand.shown(shown).unwrap_or(ShownPart::Part(part.definition.part));
            Some((part.name.clone(), shown))
        });
        shown.collect()
    }

    /// The things shown for a while that these calls make last, or end.
    fn sights_after(&self, calls: &[ScriptCall], lasts: bool) -> Vec<DefinitionId> {
        let sights = self.sights.iter().filter(|(_, sight)| !sight.until.is_empty());
        let sights = sights.filter(|(_, sight)| sight.lasts_after(calls) == Some(lasts));
        sights.map(|(name, _)| name.clone()).collect()
    }

    /// The hands that are not the usual ones.
    fn unusual_hands(&self, shown: ImportedHands) -> BTreeMap<String, ShownPart> {
        let mut hands = self.hands(shown);
        for part in self.parts {
            if hands.get(&part.name) == Some(&ShownPart::Part(part.definition.part)) {
                hands.remove(&part.name);
            }
        }
        hands
    }
}

/// The numbers of the jets whose bits are set.
fn jet_numbers(bits: u8) -> Vec<u32> {
    (0..u8::BITS).filter(|jet| bits & (1 << jet) != 0).collect()
}

/// The names of what the scripts ask for, among what a borg binds to their calls.
fn asked_by<'a, Name: Clone + 'a>(
    calls: &[ScriptCall],
    known: impl Iterator<Item = (&'a Name, AskedCall)>,
) -> Vec<Name> {
    let known: Vec<_> = known.collect();
    let asked = calls
        .iter()
        .flat_map(|call| known.iter().filter(|(_, binding)| binding.answers(*call)));
    asked.map(|(name, _)| (*name).clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::audio::SoundName;
    use crate::import::imported_step::ImportedStep;

    #[test]
    fn a_movement_has_its_marks_where_an_attack_says_how_the_unit_goes() {
        let writer = ClipWriter {
            parts: &[],
            common_animations: &AssetReference::whole(
                String::from("common.arc").try_into().expect("a valid name"),
            ),
            cancels: &[],
            camera_shots: &["duel".parse().expect("a valid identifier")],
            heard_calls: &[
                HeardCall {
                    call: ScriptCall { number: 1, value: 2 },
                    sound: CallSound::Sound(SoundName::Number(9)),
                },
                HeardCall {
                    call: ScriptCall { number: 1, value: 3 },
                    sound: CallSound::Restarts("saw".to_owned()),
                },
            ],
            continuations: &BTreeMap::new(),
            launches: &BTreeMap::from([(
                String::from("blade"),
                LaunchBinding::Call(AskedCall { call: 1, value: None }),
            )]),
            sights: &BTreeMap::from([
                (
                    "dirt".parse().expect("a valid identifier"),
                    SightBinding {
                        call: 1,
                        value: Some(3),
                        until: Vec::new(),
                    },
                ),
                (
                    "halo".parse().expect("a valid identifier"),
                    SightBinding {
                        call: 1,
                        value: Some(2),
                        until: vec![AskedCall {
                            call: 1,
                            value: Some(1),
                        }],
                    },
                ),
            ]),
            trails: &[],
            borg: BorgKind {
                family: 0,
                variant: 0,
            },
            movements: &[],
        };
        let calls = [(1, 1), (1, 2), (1, 3), (4, 5)].map(|(number, value)| ScriptCall { number, value });
        let sequence = ImportedSequence {
            steps: vec![ImportedStep {
                mark: Some(-1),
                drive: Some(3),
                camera: Some(ShotCall {
                    group: 1,
                    ticks: Some(9),
                }),
                calls: calls.to_vec(),
                ..ImportedStep::default()
            }],
            repeats_from: None,
        };
        let attack = &writer.sequence(&sequence).steps[0];
        assert_eq!((attack.mark, attack.drive), (Some(-1), Some(0.1875)));
        assert_eq!(attack.sounds, [SoundName::Number(9)]);
        assert_eq!(attack.fires, ["blade"; 3]);
        assert_eq!(attack.shows.len(), 1);
        assert_eq!(
            attack.starts_sights,
            ["halo".parse().expect("a valid identifier")]
        );
        assert!(attack.stops_sights.is_empty());
        let cue = attack
            .camera
            .as_ref()
            .map(|cue| (cue.shots.to_string(), cue.ticks));
        assert_eq!(cue, Some(("duel".to_owned(), Some(9))));
        assert_eq!(attack.restarts, ["saw"]);
        assert_eq!(attack.signals, [1, 1, 1, 4]);
        assert_eq!(attack.unanswered, [SequenceCall { number: 4, value: 5 }]);
        let movement = &writer.movement_sequence(&sequence).steps[0];
        assert_eq!((movement.mark, movement.drive), (Some(3), None));
    }

    #[test]
    fn a_step_ends_the_trails_before_it_starts_others() {
        let trail = |call, equipment, starts: &[u32]| TrailCall {
            borgs: vec![BorgKind {
                family: 10,
                variant: 0,
            }],
            call,
            value: None,
            weapon: None,
            equipment,
            starts: starts.to_vec(),
            other_teams: Vec::new(),
            part: None,
        };
        let writer = ClipWriter {
            parts: &[],
            common_animations: &AssetReference::whole(
                String::from("common.arc").try_into().expect("a valid name"),
            ),
            cancels: &[],
            heard_calls: &[],
            camera_shots: &[],
            continuations: &BTreeMap::new(),
            launches: &BTreeMap::new(),
            sights: &BTreeMap::new(),
            trails: &[
                trail(Some(1), None, &[4, 5]),
                trail(Some(2), None, &[]),
                trail(None, Some(3), &[6]),
            ],
            borg: BorgKind {
                family: 10,
                variant: 0,
            },
            movements: &[],
        };
        let trails = |calls: &[u8], equipment| {
            let calls = calls.iter().map(|&number| ScriptCall { number, value: 0 });
            let step = ImportedStep {
                calls: calls.collect(),
                equipment,
                ..ImportedStep::default()
            };
            writer.trails_of(&step)
        };
        let names = |records: &[u32]| records.iter().map(|record| format!("trail_{record}")).collect();
        assert_eq!(trails(&[1], None), (false, names(&[4, 5])));
        assert_eq!(trails(&[2, 1], Some(3)), (true, names(&[4, 5])));
        assert_eq!(trails(&[2], None), (true, Vec::new()));
        assert_eq!(trails(&[], Some(3)), (false, names(&[6])));
    }
}
