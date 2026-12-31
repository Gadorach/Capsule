use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use capsule_content::asset::{AssetReference, AssetSource};
use capsule_content::definition::borg::ClipPlace;
use capsule_model::animation::{AnimationClip, AnimationSet, ClipKey};

use super::ProfileError;

/// The clips of a file.
#[derive(Debug)]
struct DecodedFile {
    clips: HashMap<ClipKey, Arc<AnimationClip>>,
    names: BTreeMap<String, ClipKey>,
}

impl DecodedFile {
    fn clip(&self, clip: &ClipPlace) -> Option<&Arc<AnimationClip>> {
        let key = match &clip.name {
            Some(name) => *self.names.get(name)?,
            None => ClipKey {
                group: clip.group,
                index: clip.index,
            },
        };
        self.clips.get(&key)
    }
}

/// Animation files, each one decoded once for all the borgs that play it.
#[derive(Debug)]
pub struct AnimationFiles<'a> {
    assets: &'a AssetSource,
    files: HashMap<AssetReference, DecodedFile>,
}

impl<'a> AnimationFiles<'a> {
    /// Nothing is decoded until a borg needs it.
    #[must_use]
    pub fn new(assets: &'a AssetSource) -> Self {
        Self {
            assets,
            files: HashMap::new(),
        }
    }

    /// The movement of a clip, if the file has it.
    pub(super) fn clip(
        &mut self,
        file: &AssetReference,
        clip: &ClipPlace,
    ) -> Result<Option<Arc<AnimationClip>>, ProfileError> {
        if !self.files.contains_key(file) {
            let clips = self.decode(file)?;
            self.files.insert(file.clone(), clips);
        }
        Ok(self
            .files
            .get(file)
            .and_then(|decoded| decoded.clip(clip))
            .cloned())
    }

    fn decode(&self, file: &AssetReference) -> Result<DecodedFile, ProfileError> {
        let set: AnimationSet = self.assets.decode(file)?;
        let clips = set.clips.into_iter();
        Ok(DecodedFile {
            clips: clips.map(|(key, clip)| (key, Arc::new(clip))).collect(),
            names: set.names,
        })
    }
}
