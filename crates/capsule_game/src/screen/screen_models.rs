use std::collections::BTreeSet;
use std::sync::Arc;

use capsule_content::asset::ChangedFiles;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_render::model::{ModelResource, ModelStore};
use capsule_screen::board::{ModelSource, Shared};
use capsule_screen::shelf::{RecentStore, SceneShelf, ShelfError};
use tracing::{debug, warn};

use super::changes::ScreenChanges;
use super::moment::Reading;
use crate::portrait::PortraitStudio;

/// The scenes of the screens in the graphics card, kept from one screen to the next.
#[derive(Debug, Clone)]
pub struct ScreenModels {
    store: ModelStore,
    kept: RecentStore<ModelSource, ModelResource>,
    /// What is shown and played otherwise than the disc and the scripts tell.
    changes: Shared<Arc<ScreenChanges>>,
    /// What makes the pictures that take the place of the icons of the borgs, if any do.
    portraits: Shared<Option<Arc<PortraitStudio>>>,
}

impl ScreenModels {
    /// Nothing yet, the models being given to a store.
    pub fn new(store: ModelStore, library: &Arc<ContentLibrary>) -> Self {
        Self {
            portraits: Shared::new(open_studio(library, &store)),
            store,
            kept: RecentStore::new(SceneShelf::KEPT_SIZE),
            changes: Shared::new(Arc::new(ScreenChanges::of(library))),
        }
    }

    /// What stores the models.
    pub const fn store(&self) -> &ModelStore {
        &self.store
    }

    /// What is shown and played otherwise than the disc and the scripts tell.
    pub fn changes(&self) -> Arc<ScreenChanges> {
        Arc::clone(&self.changes.lock())
    }

    /// Shows and plays something else from now on.
    pub fn change(&self, changes: ScreenChanges) {
        let changes = Arc::new(changes);
        let before = std::mem::replace(&mut *self.changes.lock(), Arc::clone(&changes));
        let changed = changes.pictures.changes_since(&before.pictures);
        let changed: Vec<_> = changed.map(|name| &name.file).collect();
        self.kept.forget(|source| {
            let file = source.piece_of_file(0).map(|(file, _)| file);
            file.is_some_and(|file| changed.iter().any(|changed| changed.is_file_of(file)))
        });
    }

    /// Forgets the models that come from files that have changed, and the pictures of the borgs.
    pub fn renew(&self, changed: &ChangedFiles, library: &Arc<ContentLibrary>) {
        self.kept.forget(|source| source.comes_from(changed));
        *self.portraits.lock() = open_studio(library, &self.store);
    }

    /// Waits until the pictures of the borgs that have been asked for are made.
    pub fn finish_portraits(&self) {
        let studio = self.portraits.lock().clone();
        if let Some(studio) = studio {
            studio.finish();
        }
    }

    /// Stores the icons of the borgs, which the screens show without naming their scene.
    pub fn prepare_icons(&self, shelf: &SceneShelf) {
        let borgs = shelf.library().borgs.values();
        let icons = borgs.filter_map(|borg| borg.icon.as_ref());
        let scenes: BTreeSet<_> = icons.map(|icon| &icon.scene).collect();
        for asset in scenes {
            self.prepare(&asset.clone().into(), shelf.scene(asset));
        }
    }

    /// Reads what a screen shows with these models.
    pub(super) fn read<T>(&self, screen: &DefinitionId, read: impl FnOnce(Reading) -> T) -> T {
        read(Reading {
            screen,
            models: self,
            retouches: &self.changes().retouches,
            portraits: self.portraits.lock().clone().as_deref(),
        })
    }

    /// Stores a scene before it is shown.
    ///
    /// A file that cannot be used is left to the scripts, which may never need it.
    pub(super) fn prepare(&self, source: &ModelSource, scene: Result<Arc<SceneFile>, ShelfError>) {
        match scene {
            Ok(scene) => {
                self.get(source, &scene);
            }
            Err(error) => warn!("{:#}", anyhow::Error::from(error)),
        }
    }

    /// The model of a scene, stored the first time it is asked for.
    pub(super) fn get(&self, source: &ModelSource, scene: &SceneFile) -> Arc<ModelResource> {
        if let Some(model) = self.kept.get(source) {
            return model;
        }
        let repainted = match source {
            ModelSource::File(file) => self.changes().pictures.repainted(file, &scene.model),
            _ => None,
        };
        let shown = repainted.as_ref().unwrap_or(&scene.model);
        let model = self.store.store(shown);
        let size = shown.byte_count();
        let model = self.kept.keep(source.clone(), model, size);
        debug!(%source, size, kept = ?self.kept, "model stored");
        model
    }
}

/// The studio of the borgs that have a pose, the icons staying as they are when there is none.
fn open_studio(library: &Arc<ContentLibrary>, store: &ModelStore) -> Option<Arc<PortraitStudio>> {
    let studio = PortraitStudio::open(library, store);
    let studio = studio.unwrap_or_else(|error| {
        warn!("the pictures of the borgs cannot be made: {error}");
        None
    });
    studio.map(Arc::new)
}
