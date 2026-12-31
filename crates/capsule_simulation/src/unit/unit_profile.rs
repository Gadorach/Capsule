use std::collections::BTreeMap;
use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::borg::{BorgDefinition, ClipDefinition};
use capsule_content::definition::common::DefinitionId;
use capsule_model::animation::AnimationClip;
use capsule_model::skeleton::hanging::HangingChain;
use capsule_model::skeleton::{ClipMoment, Skeleton};
use rhai::serde::to_dynamic;
use rhai::{Dynamic, ImmutableString};
use tracing::{debug, warn};

use super::{
    AnimationFiles, AnimationState, ProfileClip, ProfileError, ProfileSequence, SwingParts, TurnedAnimations,
};

/// Between the name of a sequence and the position of one of its steps, in the name of a clip.
const STEP_SEPARATOR: char = '#';

/// Everything the units of a borg share.
///
/// It never changes, and only its name is written.
#[derive(Clone)]
pub struct UnitProfile {
    /// Name of the borg.
    pub id: DefinitionId,
    /// The borg.
    pub borg: BorgDefinition,
    /// Clips by name, the ones of the sequences included.
    pub clips: BTreeMap<String, ProfileClip>,
    /// Sequences by name.
    pub sequences: BTreeMap<String, ProfileSequence>,
    /// Joints of its model.
    pub skeleton: Arc<Skeleton>,
    /// Those that hang and swing.
    pub(crate) chains: Vec<HangingChain>,
    /// The borg as the scripts see it.
    pub(crate) script_value: Dynamic,
}

impl fmt::Debug for UnitProfile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("UnitProfile").field(&self.id).finish()
    }
}

impl UnitProfile {
    /// Name of the borg this one is a form of, or its own when it is not one.
    #[must_use]
    pub fn base_id(&self) -> &DefinitionId {
        self.borg.form_of.as_ref().unwrap_or(&self.id)
    }

    /// The borg as the scripts of one unit see it, which they read without any copy.
    ///
    /// Only one thread can read such a value at once, and several battles can share the profile.
    pub(crate) fn own_script_value(&self) -> Dynamic {
        self.script_value.clone().into_read_only().into_shared()
    }

    /// What a swing is made of, by its name.
    pub(crate) fn swing(&self, name: &str) -> SwingParts<'_> {
        SwingParts {
            hits: self.borg.swings.get(name).map_or(&[], Vec::as_slice),
            shells: self.borg.shells.get(name).map_or(&[], Vec::as_slice),
            solids: self.borg.solids.get(name).map_or(&[], Vec::as_slice),
        }
    }

    /// The pose an animation shows now, for the borg the unit becomes to leave it.
    pub(crate) fn still(&self, animation: &AnimationState) -> Option<AnimationClip> {
        let moment = animation.current()?;
        let clip = self.clips.get(moment.clip.as_str())?;
        Some(self.skeleton.still(&ClipMoment {
            clip: &clip.animation,
            frame: moment.frame,
            scale: clip.definition.scale,
            mirrored_joints: None,
            mixed: None,
        }))
    }

    /// Whether the borg has a clip or a sequence of a name.
    pub(crate) fn can_play(&self, name: &str) -> bool {
        self.clips.contains_key(name) || self.sequences.contains_key(name)
    }

    /// The clip a step of a sequence starts, with its name, if it starts one that the animation files have.
    pub(crate) fn step_clip(
        &self,
        sequence: &ProfileSequence,
        index: usize,
    ) -> Option<(ImmutableString, &ProfileClip)> {
        let name = sequence.clips.get(index)?.clone()?;
        let clip = self.clips.get(name.as_str())?;
        Some((name, clip))
    }

    /// Loads the clips of a borg.
    ///
    /// # Errors
    /// Fails when an animation file is missing or damaged.
    pub fn load(
        animations: &mut AnimationFiles,
        id: DefinitionId,
        borg: BorgDefinition,
        skeleton: Arc<Skeleton>,
    ) -> Result<Self, ProfileError> {
        let mut sequences = BTreeMap::new();
        let mut definitions: BTreeMap<String, &ClipDefinition> = borg
            .clips
            .iter()
            .map(|(name, clip)| (name.clone(), clip))
            .collect();
        for (name, sequence) in &borg.sequences {
            let mut names = Vec::with_capacity(sequence.steps.len());
            for (index, step) in sequence.steps.iter().enumerate() {
                names.push(step.clip.as_ref().map(|clip| {
                    let name = format!("{name}{STEP_SEPARATOR}{index}");
                    definitions.insert(name.clone(), clip);
                    name.into()
                }));
            }
            let sequence = ProfileSequence {
                definition: sequence.clone(),
                clips: names,
            };
            sequences.insert(name.clone(), sequence);
        }
        let mut clips = BTreeMap::new();
        let mut missing = Vec::new();
        for (name, clip) in definitions {
            let file = clip.file.as_ref().or(borg.animations.as_ref()).ok_or_else(|| {
                ProfileError::NoAnimationFile {
                    borg: id.clone(),
                    clip: name.clone(),
                }
            })?;
            let Some(animation) = animations.clip(file, &clip.place())? else {
                missing.push(name);
                continue;
            };
            let turned = match &clip.turned {
                Some(turned) => {
                    let left = animations.clip(file, &turned.left)?;
                    left.zip(animations.clip(file, &turned.right)?)
                }
                None => None,
            };
            if turned.is_none() && clip.turned.is_some() {
                missing.push(name.clone());
            }
            let clip = ProfileClip {
                definition: clip.clone(),
                animation,
                turned: turned.map(|(left, right)| TurnedAnimations { left, right }),
            };
            clips.insert(name, clip);
        }
        // The borgs of the disc share tables of sequences, some of which only suit those that fly.
        let (steps, clips_alone): (Vec<_>, Vec<_>) = missing
            .into_iter()
            .partition(|name| name.contains(STEP_SEPARATOR));
        if !steps.is_empty() {
            debug!(borg = %id, clips = %steps.join(" "), "the animation files lack clips of sequences");
        }
        if !clips_alone.is_empty() {
            warn!(borg = %id, clips = %clips_alone.join(" "), "the animation files lack clips");
        }
        let script_value = to_dynamic(&borg).map_err(|source| ProfileError::Script {
            borg: id.clone(),
            source,
        })?;
        Ok(Self {
            id,
            chains: borg.chains.values().map(HangingChain::from).collect(),
            borg,
            clips,
            sequences,
            skeleton,
            script_value,
        })
    }
}
