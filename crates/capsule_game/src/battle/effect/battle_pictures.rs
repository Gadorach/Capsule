use std::collections::HashMap;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::BattleRules;

use crate::battle::loaded_scene::LoadedScene;
use crate::battle::trail::TrailRibbons;
use crate::battle::{BattleViewError, ModelLoader};

/// The parts of pictures that are shown flat in a battle.
#[derive(Debug)]
pub struct BattlePictures {
    /// Those of the effects that are a part of a picture.
    pub effects: HashMap<DefinitionId, LoadedScene>,
    /// The shapes of the shadows, by their names in the rules.
    pub shadows: HashMap<String, LoadedScene>,
    /// What shows the trails of the weapons.
    pub trails: TrailRibbons,
}

impl BattlePictures {
    /// Cuts every picture the rules of a battle can show.
    ///
    /// # Errors
    /// Fails when a picture cannot be read or does not have one of its parts.
    pub fn load(
        library: &ContentLibrary,
        rules: &BattleRules,
        loader: &ModelLoader,
    ) -> Result<Self, BattleViewError> {
        let mut pictures = Self {
            effects: HashMap::new(),
            shadows: HashMap::new(),
            trails: TrailRibbons::load(&rules.definition().trails, loader)?,
        };
        for (id, effect) in &library.effects {
            if let (Some(scene), Some(part)) = (&effect.scene, effect.part) {
                pictures
                    .effects
                    .insert(id.clone(), loader.load_part(scene, part)?);
            }
        }
        let shadows = &rules.definition().shadows;
        for (name, shape) in &shadows.shapes {
            if let Some(picture) = &shadows.picture {
                pictures
                    .shadows
                    .insert(name.clone(), loader.load_part(picture, shape.part)?);
            }
        }
        Ok(pictures)
    }
}
