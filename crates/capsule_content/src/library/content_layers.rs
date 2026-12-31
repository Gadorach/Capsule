use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use capsule_disc::archive::{AfsArchive, UnnamedArchive};
use capsule_disc::image::DiscImage;
use tracing::{info, warn};

use super::carried_content::CarriedContent;
use super::{ContentPaths, LibraryError, SharedContent};
use crate::asset::{AssetFolder, AssetOrigin, AssetSource, DiscAssets};
use crate::definition::common::DefinitionId;
use crate::folder::ContentFolder;
use crate::import::{DiscImporter, ImportBindings, RegionProfile};
use crate::layer::{DefinitionKey, Layer, LayerError, LayerStack};
use crate::modification::{CarriedReach, Modification, ModificationRole, ModificationSet};

const BASE_LAYER: &str = "game";
const EDITION_LAYER: &str = "edition";

/// What the content is made of before its layers are merged, the first layer being the lowest one.
#[derive(Debug)]
pub struct ContentLayers {
    /// Files of the disc and of the mods.
    pub assets: AssetSource,
    /// Mods, those that are off having no layer.
    pub modifications: ModificationSet,
    /// The definitions of the game, of its edition, of the disc and of each mod.
    pub layers: Vec<Layer>,
    /// Definitions that only the mods in memory have, with what the mod of each one can change.
    pub(super) carried: BTreeMap<DefinitionKey, CarriedReach>,
    /// Definitions that only mods that are off have, which the others can still complete.
    idle: BTreeSet<DefinitionKey>,
    /// What mods that are off say of the other definitions.
    idle_parts: Vec<Layer>,
    /// Language of the pictures of the disc, if it has one.
    pub(super) language: Option<String>,
    /// Share of its usual width that a letter of a text takes.
    pub(super) letter_width: f32,
}

impl ContentLayers {
    /// Reads the content of the game, the disc and the mods.
    ///
    /// # Errors
    /// Fails when a file is missing, unreadable or not valid.
    pub fn read(paths: &ContentPaths) -> Result<Self, LibraryError> {
        let image = DiscImage::open(&paths.disc)?;
        let profile = RegionProfile::find(&paths.regions(), image.game_id())?;
        let bindings = ImportBindings::read(&paths.import(), &paths.imported_borgs())?;
        let archives = profile
            .archives(&paths.languages)
            .map(|archive| AfsArchive::open(&image, archive))
            .collect::<Result<_, _>>()?;
        let mut found = Modification::find_all(&paths.multiplayer(), &paths.modifications)?;
        found.retain(|own| {
            let id = &own.manifest.id;
            let is_replaced = paths.is_replaced(id);
            if is_replaced {
                info!(%id, "left aside: a mod in memory stands for it");
            }
            !is_replaced
        });
        let modifications = ModificationSet::choose(found, &paths.choices.modifications)?;
        let own_folder = AssetFolder {
            owner: AssetOrigin::Game,
            folder: paths.assets().into(),
        };
        let mut carried = CarriedContent::new(&paths.carried);
        // What the player has added comes after the parts of the game and after what the server gives to everybody, which it can change.
        let is_part = |modification: &&Modification| modification.role != ModificationRole::Added;
        let parts = || modifications.loaded.iter().filter(is_part);
        let added = || {
            modifications
                .loaded
                .iter()
                .filter(|modification| !is_part(modification))
        };
        let folders = iter::once(own_folder)
            .chain(parts().filter_map(files_of))
            .chain(carried.changed_files())
            .chain(added().filter_map(files_of));
        let disc = DiscAssets {
            unnamed_archives: vec![UnnamedArchive::open(&image, &profile.audio.archive)?],
            image,
            archives,
        };
        let assets = AssetSource::new(disc).with_folders(folders);

        let mut layers = vec![Layer::read(BASE_LAYER.to_owned(), paths.definitions())?];
        let language = profile.language(&paths.languages).map(|known| &known.language);
        let edition = paths.edition(&profile.game_id);
        let edition_in = language.map(|language| paths.edition_in(&profile.game_id, language));
        let edition_rules = match &paths.shared {
            Some(SharedContent { edition, .. }) => {
                paths.edition_rules(&RegionProfile::find(&paths.regions(), edition)?.game_id)
            }
            None => paths.edition_rules(&profile.game_id),
        };
        for folder in [edition, edition_rules].into_iter().chain(edition_in) {
            if folder.is_dir() {
                layers.push(Layer::read(EDITION_LAYER.to_owned(), &folder)?);
            }
        }
        let importer = DiscImporter {
            assets: &assets,
            profile: &profile,
            bindings: &bindings,
        };
        layers.push(importer.import()?);
        if paths.shared.is_some() {
            layers.push(Layer::read(EDITION_LAYER.to_owned(), paths.shared_content())?);
        }
        let mut idle = idle_keys(&modifications);
        idle.retain(|key| !layers.iter().any(|layer| layer.definitions.contains_key(key)));
        add_layers(parts(), &mut layers)?;
        carried.read(CarriedReach::Everything, &mut layers)?;
        add_layers(added(), &mut layers)?;
        carried.read(CarriedReach::Additions, &mut layers)?;
        carried.add_files(&assets);
        idle.retain(|key| !carried.keys.contains_key(key));
        let idle_parts = idle_parts(&modifications, &layers);
        Ok(Self {
            language: language.cloned(),
            letter_width: profile.letter_width,
            assets,
            modifications,
            layers,
            carried: carried.keys,
            idle,
            idle_parts,
        })
    }

    /// An empty stack on which the layers can be put.
    #[must_use]
    pub fn stack(&self) -> LayerStack {
        LayerStack::beside(self.idle.clone()).with_idle_parts(self.idle_parts.clone())
    }

    /// Puts what a mod is about to have in the place of what its files have.
    pub fn redraft(&mut self, modification: &DefinitionId, draft: Layer) {
        let layers = &mut self.layers;
        match layers
            .iter_mut()
            .find(|layer| layer.name == modification.as_str())
        {
            Some(layer) => layer.definitions = draft.definitions,
            None => layers.push(Layer {
                name: modification.to_string(),
                ..draft
            }),
        }
    }
}

/// The files of a mod, if it has any.
fn files_of(modification: &Modification) -> Option<AssetFolder> {
    Some(AssetFolder {
        owner: AssetOrigin::Modification(modification.manifest.id.clone()),
        folder: modification.assets_folder()?.into(),
    })
}

/// Puts what some mods say on top of the other layers.
fn add_layers<'a>(
    modifications: impl Iterator<Item = &'a Modification>,
    layers: &mut Vec<Layer>,
) -> Result<(), LayerError> {
    for modification in modifications {
        let manifest = &modification.manifest;
        info!(id = %manifest.id, version = %manifest.version, "mod loaded");
        if let Some(folder) = modification.definitions_folder() {
            layers.push(Layer::read(manifest.id.to_string(), &folder)?);
        }
    }
    Ok(())
}

/// The definitions of the mods that are off, those that cannot be named being left alone.
fn idle_keys(modifications: &ModificationSet) -> BTreeSet<DefinitionKey> {
    let keys = of_idle(modifications, |_, folder| Layer::keys(folder.clone()));
    keys.into_iter().flatten().collect()
}

/// What the mods that are off say of the definitions of some layers, those that cannot be read being left alone.
fn idle_parts(modifications: &ModificationSet, layers: &[Layer]) -> Vec<Layer> {
    let is_known = |key: &DefinitionKey| layers.iter().any(|layer| layer.definitions.contains_key(key));
    let parts = of_idle(modifications, |name, folder| {
        let mut part = Layer::new(name.to_owned());
        for key in Layer::keys(folder.clone())?.iter().filter(|key| is_known(key)) {
            let read = Layer::read_definition(name.to_owned(), folder.clone(), key)?;
            part.definitions.extend(read.definitions);
        }
        Ok(part)
    });
    parts
        .into_iter()
        .filter(|part| !part.definitions.is_empty())
        .collect()
}

/// Reads something in the definitions of each mod that is off, those that are not valid being left alone.
fn of_idle<T>(
    modifications: &ModificationSet,
    read: impl Fn(&str, &ContentFolder) -> Result<T, LayerError>,
) -> Vec<T> {
    let mut found = Vec::new();
    for modification in &modifications.idle {
        let id = &modification.manifest.id;
        let Some(folder) = modification.definitions_folder() else {
            continue;
        };
        match read(id.as_str(), &folder.into()) {
            Ok(read) => found.push(read),
            Err(error) => warn!(%id, "a mod that is off is not valid: {error}"),
        }
    }
    found
}
