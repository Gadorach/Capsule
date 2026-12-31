use capsule_content::definition::trail::TrailRules;

use crate::battle::loaded_scene::LoadedScene;
use crate::battle::{BattleViewError, ModelLoader};

/// The ribbons that show the trails, which their places stretch.
#[derive(Debug)]
pub struct TrailRibbons {
    /// The one of a trail without picture.
    pub(super) plain: LoadedScene,
    /// One for each picture of the rules.
    pub(super) pictures: Vec<LoadedScene>,
}

impl TrailRibbons {
    /// Cuts the ribbons of the rules.
    ///
    /// # Errors
    /// Fails when a picture cannot be read.
    pub fn load(rules: &TrailRules, loader: &ModelLoader) -> Result<Self, BattleViewError> {
        let pictures = rules.pictures.iter().map(|picture| loader.load_ribbon(picture));
        Ok(Self {
            plain: loader.plain_ribbon(),
            pictures: pictures.collect::<Result<_, _>>()?,
        })
    }
}
