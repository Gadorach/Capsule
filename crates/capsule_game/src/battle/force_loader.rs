use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use capsule_content::asset::AssetReference;
use capsule_content::definition::battle::{BattlePlan, ColourDraw, WaveAct, WaveSource};
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, ForceDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_simulation::unit::{AnimationFiles, UnitProfile};

use super::loaded_forces::LoadedForces;
use super::loaded_model::LoadedModel;
use super::loaded_scene::LoadedScene;
use super::{BattleViewError, ModelLoader};

/// Loads the borgs of a battle, each one once.
#[derive(Debug)]
pub struct ForceLoader<'a> {
    library: &'a ContentLibrary,
    animations: AnimationFiles<'a>,
    loader: &'a ModelLoader<'a>,
    models: HashMap<AssetReference, Arc<LoadedModel>>,
    scenes: HashMap<AssetReference, Arc<LoadedScene>>,
    profiles: BTreeMap<DefinitionId, Arc<UnitProfile>>,
}

impl<'a> ForceLoader<'a> {
    /// A loader that has not loaded anything yet.
    pub fn new(library: &'a ContentLibrary, loader: &'a ModelLoader<'a>) -> Self {
        Self {
            library,
            animations: AnimationFiles::new(&library.assets),
            loader,
            models: HashMap::new(),
            scenes: HashMap::new(),
            profiles: BTreeMap::new(),
        }
    }

    /// Loads every borg of a plan, and the one that the rules of the teams send after them.
    ///
    /// # Errors
    /// Fails when a borg or its colour does not exist, or when its files are not valid.
    pub fn load(
        mut self,
        plan: &BattlePlan,
        force: &ForceDefinition,
    ) -> Result<LoadedForces, BattleViewError> {
        for team in &plan.teams {
            if let Some(last_resort) = force.last_resort.as_ref().filter(|_| team.outlives_squads) {
                self.borg(last_resort, None)?;
            }
            for member in team.commanders.iter().flat_map(|commander| &commander.squad) {
                self.borg(&member.borg, member.colour.as_ref())?;
            }
            for step in team.waves.iter().flatten() {
                if let WaveAct::Send(unit) = &step.act
                    && let WaveSource::Borg(borg) = &unit.source
                {
                    self.borg(borg, None)?;
                    self.drawn_colours(borg, &plan.wave_colours)?;
                }
            }
        }
        let library = self.library;
        let effects = library.effects.values().filter(|effect| effect.part.is_none());
        for scene in effects.filter_map(|effect| effect.scene.as_ref()) {
            self.scene(scene)?;
        }
        Ok(LoadedForces {
            profiles: self.profiles,
            models: self.models,
            scenes: self.scenes,
        })
    }

    /// Loads a borg in every colour that a unit of the waves can draw.
    fn drawn_colours(&mut self, id: &DefinitionId, draws: &[ColourDraw]) -> Result<(), BattleViewError> {
        let library = self.library;
        for borg in library.with_forms(id).into_values() {
            let colours = draws.iter().flat_map(|draw| &draw.colours);
            for appearance in colours.filter_map(|colour| borg.appearances.get(colour)) {
                self.model(appearance)?;
            }
        }
        Ok(())
    }

    /// Loads a borg and everything it turns into.
    fn borg(&mut self, id: &DefinitionId, colour: Option<&String>) -> Result<(), BattleViewError> {
        let library = self.library;
        let borg = library
            .borgs
            .get(id)
            .ok_or_else(|| BattleViewError::UnknownDefinition {
                key: DefinitionKey {
                    kind: DefinitionKind::Borg,
                    id: id.clone(),
                },
            })?;
        let colour = colour.unwrap_or(&borg.default_colour);
        if !borg.appearances.contains_key(colour) {
            return Err(BattleViewError::UnknownColour {
                borg: id.clone(),
                colour: colour.clone(),
            });
        }
        for (id, form) in library.with_forms(id) {
            let appearance = form.appearances.get(colour);
            let appearance = appearance.or_else(|| form.appearances.get(&form.default_colour));
            if let Some(appearance) = appearance {
                self.form(id, form, appearance)?;
            }
        }
        Ok(())
    }

    fn form(
        &mut self,
        id: &DefinitionId,
        borg: &BorgDefinition,
        appearance: &AssetReference,
    ) -> Result<(), BattleViewError> {
        let model = self.model(appearance)?;
        if self.profiles.contains_key(id) {
            return Ok(());
        }
        let skeleton = Arc::clone(&model.model().skeleton);
        let profile = UnitProfile::load(&mut self.animations, id.clone(), borg.clone(), skeleton)?;
        self.profiles.insert(id.clone(), Arc::new(profile));
        for asset in borg.projectiles.values().filter_map(|shot| shot.model.as_ref()) {
            self.model(asset)?;
        }
        for shot in borg.projectiles.values() {
            let beam = shot.beam.as_ref().map(|beam| &beam.picture.scene);
            let link = shot.link.as_ref().map(|link| &link.picture.scene);
            let pieces = shot.pieces().filter_map(|piece| piece.scene.as_ref());
            for asset in beam.into_iter().chain(link).chain(pieces) {
                self.scene(asset)?;
            }
        }
        let shot_jets = borg.projectiles.values().filter_map(|shot| shot.jet.as_ref());
        for flame in borg.jets.iter().chain(shot_jets).flat_map(|jet| &jet.flames) {
            self.scene(&flame.picture.scene)?;
        }
        Ok(())
    }

    fn scene(&mut self, asset: &AssetReference) -> Result<Arc<LoadedScene>, BattleViewError> {
        if let Some(scene) = self.scenes.get(asset) {
            return Ok(Arc::clone(scene));
        }
        let scene = Arc::new(self.loader.load_scene(asset)?);
        self.scenes.insert(asset.clone(), Arc::clone(&scene));
        Ok(scene)
    }

    /// Loads a model, with the pieces of its file that show the projectiles and the effects of a borg.
    fn model(&mut self, asset: &AssetReference) -> Result<Arc<LoadedModel>, BattleViewError> {
        if let Some(model) = self.models.get(asset) {
            return Ok(Arc::clone(model));
        }
        let model = Arc::new(LoadedModel::new(self.scene(asset)?));
        self.models.insert(asset.clone(), Arc::clone(&model));
        Ok(model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::BattleSetup;
    use crate::tested_discs::{discs, library};
    use crate::tested_graphics::painter;

    /// A borg whose special attack is the only one that shows pieces of its file.
    const BORG: &str = "pl0615";

    #[test]
    fn the_pieces_of_the_file_of_every_borg_are_there() {
        for disc in discs() {
            let library = library(&disc).expect("the content");
            let painter = painter().expect("a graphics card");
            let mut setup = BattleSetup::first(&library).expect("a battle");
            setup.units[0].borg = BORG.parse().expect("a name");
            let rules = &library.rules[&setup.rules];
            let loader = ModelLoader {
                library: &library,
                models: painter.scenes.models(),
            };
            let forces = ForceLoader::new(&library, &loader);
            let forces = forces
                .load(&setup.order(rules, 1).plan, &rules.force)
                .expect("the borgs");
            for (id, profile) in &forces.profiles {
                let borg = &profile.borg;
                assert!(
                    forces
                        .scenes
                        .contains_key(&borg.appearances[&borg.default_colour]),
                    "{id}"
                );
            }
        }
    }
}
