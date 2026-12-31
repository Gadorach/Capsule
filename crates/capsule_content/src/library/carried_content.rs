use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tracing::{info, warn};

use super::LibraryError;
use crate::asset::{AssetFolder, AssetName, AssetOrigin, AssetSource, EditFile};
use crate::definition::DefinitionKind;
use crate::folder::ContentFolder;
use crate::layer::{DefinitionKey, Layer};
use crate::modification::{CarriedModification, CarriedReach};

/// The kinds that change nothing until another definition names one, and the borgs, which are there to be chosen.
const KINDS: [DefinitionKind; 13] = [
    DefinitionKind::Borg,
    DefinitionKind::Action,
    DefinitionKind::CameraShots,
    DefinitionKind::LightFade,
    DefinitionKind::Glow,
    DefinitionKind::Dye,
    DefinitionKind::Behaviour,
    DefinitionKind::Routine,
    DefinitionKind::Effect,
    DefinitionKind::Script,
    DefinitionKind::Table,
    DefinitionKind::Voice,
    DefinitionKind::Sound,
];

/// The mods that are only in memory.
#[derive(Debug)]
pub(super) struct CarriedContent<'a> {
    modifications: &'a [Arc<CarriedModification>],
    /// The names of the definitions that nothing below them has, with what the mod of each one can change.
    pub(super) keys: BTreeMap<DefinitionKey, CarriedReach>,
}

impl<'a> CarriedContent<'a> {
    /// The given mods, which are read afterwards.
    pub(super) const fn new(modifications: &'a [Arc<CarriedModification>]) -> Self {
        Self {
            modifications,
            keys: BTreeMap::new(),
        }
    }

    fn reaching(&self, reach: CarriedReach) -> impl Iterator<Item = &'a CarriedModification> + use<'a> {
        let modifications = self.modifications.iter().map(Arc::as_ref);
        modifications.filter(move |modification| modification.reach() == reach)
    }

    /// The files of the mods that change everything.
    pub(super) fn changed_files(&self) -> impl Iterator<Item = AssetFolder> + use<'a> {
        let changing = self.reaching(CarriedReach::Everything);
        changing.map(|modification| owned_by(modification, modification.assets_folder()))
    }

    /// Puts the files of the mods that only add something among the others, those that would change one being left out.
    pub(super) fn add_files(&self, assets: &AssetSource) {
        for modification in self.reaching(CarriedReach::Additions) {
            assets.join(owned_by(modification, added_files(modification, assets)));
        }
    }

    /// Puts what the mods of a reach bring on top of the other layers.
    ///
    /// What has the name of something that is already there is left out of the mods that only add something, as what would change the game by being there.
    ///
    /// # Errors
    /// Fails when a file is not valid.
    pub(super) fn read(&mut self, reach: CarriedReach, layers: &mut Vec<Layer>) -> Result<(), LibraryError> {
        for modification in self.reaching(reach) {
            let id = modification.id();
            info!(%id, version = %modification.manifest().version, "mod in memory loaded");
            let folder = modification.definitions_folder();
            if folder.exists() {
                let mut layer = Layer::read(id.to_string(), folder)?;
                let mut new = BTreeSet::new();
                layer.definitions.retain(|key, _| {
                    let is_new = !layers.iter().any(|other| other.definitions.contains_key(key));
                    let is_kept = reach == CarriedReach::Everything || is_new && KINDS.contains(&key.kind);
                    if !is_kept {
                        warn!(%id, %key, "left out: this mod in memory only adds what changes nothing else");
                    }
                    if is_new && is_kept {
                        new.insert(key.clone());
                    }
                    is_kept
                });
                self.keys.extend(new.into_iter().map(|key| (key, reach)));
                layers.push(layer);
            }
        }
        Ok(())
    }
}

fn owned_by(modification: &CarriedModification, folder: ContentFolder) -> AssetFolder {
    AssetFolder {
        owner: AssetOrigin::Modification(modification.id().clone()),
        folder,
    }
}

/// The files of a mod that have a name of their own, with the changes of their models.
fn added_files(modification: &CarriedModification, assets: &AssetSource) -> ContentFolder {
    let folder = modification.assets_folder();
    let ContentFolder::Memory(files) = &folder else {
        return folder;
    };
    let is_new = |path: &str| {
        AssetName::try_from(path.to_owned())
            .is_ok_and(|name| !EditFile::is_change(path) && !assets.contains(&name))
    };
    let own: BTreeSet<_> = files.paths().filter(|path| is_new(path)).collect();
    let kept = files.keeping(|path| {
        let is_kept = own.contains(path) || own.iter().any(|own| EditFile::is_change_of(path, own));
        if !is_kept {
            warn!(id = %modification.id(), path, "left out: a mod in memory cannot change the files of others");
        }
        is_kept
    });
    ContentFolder::Memory(kept)
}
