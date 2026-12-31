use std::sync::Arc;

use capsule_content::asset::ChangedFiles;
use capsule_content::library::ContentLibrary;
use capsule_render::model::ModelStore;
use capsule_screen::player::ScreenOpening;
use capsule_screen::shelf::SceneShelf;
use capsule_simulation::battle::UnitThreads;
use rhai::Dynamic;

use super::ActivityOrder;
use crate::activity::ActivityError;
use crate::activity::current_activity::Activity;
use crate::background::Pending;
use crate::battle::{BattleView, ModelLoader};
use crate::screen::{ScreenModels, ScreenView};

/// Name of the threads that load.
const LOADER: &str = "loader";

/// Something that is being loaded.
pub(in crate::activity) type PendingActivity = Pending<Result<Activity, ActivityError>>;

/// Loads screens and battles, with their models in the graphics card.
#[derive(Debug, Clone)]
pub(in crate::activity) struct ActivityLoader {
    library: Arc<ContentLibrary>,
    shelf: SceneShelf,
    models: ScreenModels,
    /// Where the units of the battles think and act.
    threads: UnitThreads,
}

impl ActivityLoader {
    /// Nothing is loaded yet.
    pub(in crate::activity) fn new(
        library: Arc<ContentLibrary>,
        store: ModelStore,
        threads: UnitThreads,
    ) -> Self {
        Self {
            shelf: SceneShelf::new(Arc::clone(&library)),
            models: ScreenModels::new(store, &library),
            library,
            threads,
        }
    }

    /// Where the units of the battles think and act.
    pub(in crate::activity) const fn threads(&self) -> UnitThreads {
        self.threads
    }

    /// Loads something at once.
    ///
    /// # Errors
    /// Fails when the screen or the battle cannot be used.
    pub(in crate::activity) fn load(&self, order: ActivityOrder) -> Result<Activity, ActivityError> {
        match order {
            ActivityOrder::Screen { opening, .. } => Ok(Activity::Screen(self.screen(*opening)?)),
            ActivityOrder::Battle { order, overlay } => {
                let mut view = Box::new(BattleView::new(&self.library, *order, &self.model_loader())?);
                view.set_threads(self.threads);
                let overlay = overlay.map(|opening| {
                    self.screen(ScreenOpening {
                        battle: told(&view)?,
                        ..*opening
                    })
                });
                Ok(Activity::Battle {
                    overlay: overlay.transpose()?,
                    view,
                })
            }
        }
    }

    /// Forgets what comes from files that have changed, and shows them as they are now in what is already loaded.
    ///
    /// # Errors
    /// Fails when one of the files cannot be used, what has not been changed yet staying as it was.
    pub(in crate::activity) fn renew<'a>(
        &self,
        changed: &ChangedFiles,
        activities: impl IntoIterator<Item = &'a mut Activity>,
    ) -> Result<(), ActivityError> {
        let old = self.shelf.renew(changed);
        self.models.renew(changed, &self.library);
        let loader = self.model_loader();
        for activity in activities {
            if let Activity::Battle { view, .. } = activity {
                view.renew(&loader, changed)?;
            }
            if let Some(screen) = activity.screen_mut() {
                screen.renew(&old)?;
            }
        }
        Ok(())
    }

    /// Waits until the pictures of the borgs that have been shown are made, and shows them on a screen.
    pub(in crate::activity) fn finish_portraits(&self, screen: Option<&mut ScreenView>) {
        self.models.finish_portraits();
        if let Some(screen) = screen {
            screen.read_again();
        }
    }

    /// Waits until the pictures of the models that have been drawn are as large as they can be.
    pub(in crate::activity) fn finish_pictures(&self) {
        self.models.store().finish_pictures();
    }

    fn model_loader(&self) -> ModelLoader<'_> {
        ModelLoader {
            library: &self.library,
            models: self.models.store(),
        }
    }

    /// Loads something in another thread, while the pictures go on.
    ///
    /// # Errors
    /// Fails when the system refuses another thread.
    pub(in crate::activity) fn start(&self, order: ActivityOrder) -> Result<PendingActivity, ActivityError> {
        let loader = self.clone();
        let load = move || {
            loader.models.prepare_icons(&loader.shelf);
            loader.load(order)
        };
        Pending::start(LOADER, load).map_err(ActivityError::NoLoader)
    }

    fn screen(&self, opening: ScreenOpening) -> Result<Box<ScreenView>, ActivityError> {
        Ok(Box::new(ScreenView::open(&self.shelf, &self.models, opening)?))
    }
}

/// The battle, as the scripts read it.
pub(in crate::activity) fn told(view: &BattleView) -> Result<Dynamic, ActivityError> {
    rhai::serde::to_dynamic(view.report()).map_err(ActivityError::Report)
}
