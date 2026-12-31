use std::collections::BTreeMap;
use std::iter::once;
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_content::definition::borg::ClipDefinition;
use capsule_content::definition::borg::sequence::SequenceDefinition;
use capsule_model::animation::ClipKey;
use capsule_model::edit::MovementOwner;
use capsule_model::scene::{BodyMotion, RootMotion};
use capsule_modelling::document::{DocumentMovement, ModelDocument};

/// Beginnings of the names of the clips whose pace the unit takes over, even when they do not move it themselves.
const PACED: [&str; 2] = ["dash_", "flinch_"];

/// What the game does with the clips of the file of a borg.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipUses {
    /// Those it finds by their position, with their names.
    placed: BTreeMap<ClipKey, (String, BodyMotion)>,
    /// Those it finds by their name in the file.
    named: BTreeMap<String, BodyMotion>,
}

impl ClipUses {
    /// Reads what a borg does with the clips of its own file, from its clips and its sequences.
    ///
    /// A clip has the name and the size of its first use, and its root does as much as in the one where it does the most.
    pub fn of(
        clips: &BTreeMap<String, ClipDefinition>,
        sequences: &BTreeMap<String, SequenceDefinition>,
        file: Option<&AssetReference>,
    ) -> Self {
        let mut uses = Self::default();
        let is_own = |clip: &ClipDefinition| clip.file.is_none() || clip.file.as_ref() == file;
        for (name, clip) in clips.iter().filter(|(_, clip)| is_own(clip)) {
            uses.add(name, clip, false);
        }
        for (name, sequence) in sequences {
            for (position, step) in sequence.steps.iter().enumerate() {
                let Some(clip) = step.clip.as_ref().filter(|clip| is_own(clip)) else {
                    continue;
                };
                let later = sequence.steps.iter().skip(position + 1);
                let mut steps = once(step).chain(later.take_while(|later| later.clip.is_none()));
                uses.add(name, clip, steps.any(|step| step.moves_unit == Some(true)));
            }
        }
        uses
    }

    /// What the borg calls a clip that it finds by its position.
    pub fn name(&self, key: ClipKey) -> Option<&String> {
        self.placed.get(&key).map(|(name, _)| name)
    }

    /// Makes each movement of the body play as it does in the game.
    pub fn give_motions(&self, document: &mut ModelDocument) {
        for movement in &mut document.movements {
            let motion = self.motion(movement);
            if motion != movement.motion {
                Arc::make_mut(movement).motion = motion;
            }
        }
    }

    /// How a movement is played, a copy that nothing asks for being for the same use as the clip it comes from.
    fn motion(&self, movement: &DocumentMovement) -> BodyMotion {
        let placed = |owner| match owner {
            MovementOwner::Body(key) => self.placed.get(&key).map(|(_, motion)| *motion),
            MovementOwner::Part { .. } => None,
        };
        let name = movement.name.as_ref();
        let named = name.and_then(|name| self.named.get(name).copied());
        let motion = placed(movement.owner).or(named);
        motion
            .or_else(|| placed(movement.source?))
            .unwrap_or(movement.motion)
    }

    /// Counts a use of a clip, which moves the unit by itself or because the sequence asks it to.
    fn add(&mut self, name: &str, clip: &ClipDefinition, is_moved: bool) {
        let root = if clip.moves_model {
            RootMotion::Whole
        } else if clip.moves_unit || is_moved || PACED.iter().any(|kind| name.starts_with(kind)) {
            RootMotion::Travel
        } else {
            RootMotion::Still
        };
        let motion = BodyMotion {
            root,
            size: clip.scale,
        };
        let used = match &clip.name {
            Some(own) => self.named.entry(own.clone()).or_insert(motion),
            None => {
                let key = ClipKey {
                    group: clip.group,
                    index: clip.index,
                };
                let placed = self.placed.entry(key);
                &mut placed.or_insert_with(|| (name.to_owned(), motion)).1
            }
        };
        used.root = used.root.max(root);
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::AnimationClip;
    use capsule_model::scene::SceneFile;
    use capsule_modelling::document::NamedClip;

    use super::*;

    const fn key(index: u8) -> ClipKey {
        ClipKey { group: 0, index }
    }

    fn uses() -> ClipUses {
        let clips = toml::from_str(
            r#"
            [idle]
            index = 1
            [walk]
            index = 2
            scale = 0.5
            [dash_side]
            index = 3
            [hop]
            name = "jumping"
            moves_unit = true
            [away]
            file = { file = "other.pzz", entry = 1 }
            index = 5
            moves_unit = true
            "#,
        );
        let sequences = toml::from_str(
            r#"
            near_0.steps = [{ clip = { index = 2 } }, { mark = 1, moves_unit = true }, { clip = { index = 4 } }]
            opening_0.steps = [{ clip = { index = 4, moves_model = true } }]
            "#,
        );
        ClipUses::of(&clips.expect("clips"), &sequences.expect("sequences"), None)
    }

    #[test]
    fn a_clip_has_the_name_of_its_first_use_and_the_most_of_all() {
        let uses = uses();
        let placed = |index| {
            let (name, motion) = uses.placed.get(&key(index))?;
            Some((name.as_str(), motion.root, motion.size))
        };
        assert_eq!(placed(1), Some(("idle", RootMotion::Still, 1.0)));
        assert_eq!(placed(2), Some(("walk", RootMotion::Travel, 0.5)));
        assert_eq!(placed(3), Some(("dash_side", RootMotion::Travel, 1.0)));
        assert_eq!(placed(4), Some(("near_0", RootMotion::Whole, 1.0)));
        assert_eq!(placed(5), None);
        assert_eq!(uses.name(key(1)).map(String::as_str), Some("idle"));
    }

    #[test]
    fn a_movement_that_the_game_finds_by_its_name_plays_as_it_asks() {
        let clip = |index, name: Option<&str>| NamedClip {
            key: key(index),
            name: name.map(str::to_owned),
            clip: AnimationClip::default(),
        };
        let clips = vec![
            clip(1, None),
            clip(2, None),
            clip(6, Some("jumping")),
            clip(7, None),
        ];
        let mut document = ModelDocument::open(SceneFile::default(), clips);
        Arc::make_mut(&mut document.movements[3]).source = Some(MovementOwner::Body(key(4)));
        uses().give_motions(&mut document);
        let roots: Vec<_> = document
            .movements
            .iter()
            .map(|movement| movement.motion.root)
            .collect();
        assert_eq!(
            roots,
            [
                RootMotion::Still,
                RootMotion::Travel,
                RootMotion::Travel,
                RootMotion::Whole
            ]
        );
    }
}
