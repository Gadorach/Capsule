use std::sync::Arc;

use capsule_model::scene::SceneFile;

use super::scene_key::SceneKey;

/// Scenes a shelf has forgotten because their files have changed, to find what takes their place.
#[derive(Debug)]
pub struct OldScenes(pub(super) Vec<(SceneKey, Arc<SceneFile>)>);

impl OldScenes {
    /// What a scene was made from, if it is one of them.
    pub(super) fn key(&self, scene: &Arc<SceneFile>) -> Option<&SceneKey> {
        let mut scenes = self.0.iter();
        let (key, _) = scenes.find(|(_, old)| Arc::ptr_eq(old, scene))?;
        Some(key)
    }
}
