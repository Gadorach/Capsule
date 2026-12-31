use std::collections::{HashMap, HashSet};
use std::io;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use capsule_content::asset::{AssetReference, PictureReference};
use capsule_content::definition::PortraitDefinition;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_render::model::{ModelResource, ModelStore};
use capsule_render::queue::WorkQueue;
use capsule_screen::board::Shared;
use capsule_screen::shelf::{BorgOnShow, RecentStore};
use tracing::{debug, warn};

use super::{PortraitError, PortraitOrder, PortraitPainter, PortraitSubject};

/// Name of the thread that makes the pictures.
const PHOTOGRAPHER: &str = "photographer";
/// Memory the pictures that are kept may take, in bytes: those of all the borgs of the game at a usual density.
const KEPT_SIZE: NonZeroUsize = NonZeroUsize::new(256 << 20).unwrap();

/// The borgs that pose, by the piece of the scene of their icon.
type Subjects = HashMap<AssetReference, HashMap<usize, Arc<PortraitSubject>>>;

/// Makes the pictures of the borgs whose icons are shown, in a thread of its own.
#[derive(Debug)]
pub struct PortraitStudio {
    subjects: Subjects,
    kept: RecentStore<PictureReference, ModelResource>,
    /// The icons whose picture is being made or cannot be.
    asked: Shared<HashSet<PictureReference>>,
    queue: Arc<WorkQueue<PortraitOrder>>,
    thread: Option<JoinHandle<()>>,
}

impl PortraitStudio {
    /// A studio for the borgs the content gives a pose to, or nothing when there is none.
    ///
    /// # Errors
    /// Fails when the system refuses another thread.
    pub fn open(library: &Arc<ContentLibrary>, store: &ModelStore) -> io::Result<Option<Self>> {
        let subjects = subjects(library);
        if subjects.is_empty() {
            return Ok(None);
        }
        let kept = RecentStore::new(KEPT_SIZE);
        let asked = Shared::default();
        let queue = Arc::new(WorkQueue::default());
        let work = PortraitWork {
            store: store.clone(),
            library: Arc::clone(library),
            kept: kept.clone(),
            asked: asked.clone(),
            queue: Arc::clone(&queue),
        };
        let thread = thread::Builder::new()
            .name(PHOTOGRAPHER.to_owned())
            .spawn(move || work.run())?;
        Ok(Some(Self {
            subjects,
            kept,
            asked,
            queue,
            thread: Some(thread),
        }))
    }

    /// Whether a piece of a scene is the icon of a borg that poses.
    pub fn has(&self, scene: &AssetReference, piece: usize) -> bool {
        self.subject(scene, piece).is_some()
    }

    /// What takes the place of an icon, or nothing until it is made, which the first call asks for.
    pub fn portrait(
        &self,
        scene: &AssetReference,
        piece: usize,
        icons: &Arc<SceneFile>,
    ) -> Option<Arc<ModelResource>> {
        let subject = self.subject(scene, piece)?;
        let icon = PictureReference {
            scene: scene.clone(),
            piece,
        };
        if let Some(portrait) = self.kept.get(&icon) {
            return Some(portrait);
        }
        if self.asked.lock().insert(icon.clone()) {
            self.queue.add(PortraitOrder {
                icon,
                scene: Arc::clone(icons),
                subject: Arc::clone(subject),
            });
        }
        None
    }

    /// Waits until every picture that has been asked for is made.
    pub fn finish(&self) {
        self.queue.finish();
    }

    fn subject(&self, scene: &AssetReference, piece: usize) -> Option<&Arc<PortraitSubject>> {
        self.subjects.get(scene)?.get(&piece)
    }
}

impl Drop for PortraitStudio {
    fn drop(&mut self) {
        self.queue.close();
        if let Some(thread) = self.thread.take() {
            // A thread that has failed has already told why.
            let _ = thread.join();
        }
    }
}

/// The borgs that pose, the first one of those that share an icon.
fn subjects(library: &ContentLibrary) -> Subjects {
    let mut subjects = Subjects::new();
    for portraits in library.portraits.values() {
        for (icon, subject) in subjects_of(portraits, library) {
            let pieces = subjects.entry(icon.scene).or_default();
            pieces.entry(icon.piece).or_insert_with(|| Arc::new(subject));
        }
    }
    subjects
}

fn subjects_of(
    portraits: &PortraitDefinition,
    library: &ContentLibrary,
) -> impl Iterator<Item = (PictureReference, PortraitSubject)> {
    portraits.borgs.iter().filter_map(|(id, pose)| {
        let borg = library.borgs.get(id)?;
        let subject = PortraitSubject {
            borg: BorgOnShow {
                borg: id.clone(),
                colour: borg.default_colour.clone(),
                movement: pose.movement.clone(),
                movement_of: pose.movement_of.clone(),
                rules: portraits.rules.clone(),
            },
            pose: pose.clone(),
            light: portraits.light,
            density: portraits.density,
            margin: portraits.margin,
        };
        Some((borg.icon.clone()?, subject))
    })
}

/// The work of the thread.
struct PortraitWork {
    store: ModelStore,
    library: Arc<ContentLibrary>,
    kept: RecentStore<PictureReference, ModelResource>,
    asked: Shared<HashSet<PictureReference>>,
    queue: Arc<WorkQueue<PortraitOrder>>,
}

impl Drop for PortraitWork {
    fn drop(&mut self) {
        // Whoever waits for the pictures would wait for ever.
        self.queue.close();
    }
}

impl PortraitWork {
    /// Makes the pictures until nobody asks for them any more.
    fn run(&self) {
        let mut painter = None;
        while let Some(order) = self.queue.next() {
            let painter = painter.get_or_insert_with(|| {
                PortraitPainter::new(self.store.graphics().clone(), Arc::clone(&self.library))
            });
            let beginning = Instant::now();
            let borg = &order.subject.borg.borg;
            match self.make(painter, &order) {
                Ok(()) => debug!(%borg, elapsed = ?beginning.elapsed(), "portrait made"),
                Err(error) => {
                    let error = anyhow::Error::from(error);
                    warn!(%borg, "the picture of a borg cannot be made: {error:#}");
                }
            }
        }
    }

    /// Makes a picture, unless the icon already has one of its own.
    fn make(&self, painter: &mut PortraitPainter, order: &PortraitOrder) -> Result<(), PortraitError> {
        let Some(model) = painter.paint(order)? else {
            return Ok(());
        };
        let portrait = self.store.store(&model);
        self.kept.keep(order.icon.clone(), portrait, model.byte_count());
        self.asked.lock().remove(&order.icon);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use capsule_content::modification::ContentChoices;

    use super::*;
    use crate::tested_discs::{discs, library_with};
    use crate::tested_graphics;

    /// The mod that gives the borgs their poses.
    const MOD: &str = "high_definition";
    /// A borg that moves while it poses, whose scarf flies behind it.
    const SCARFED: &str = "pl0005";

    fn library_of(disc: &Path) -> Arc<ContentLibrary> {
        let choices = ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        };
        let library = library_with(disc, "mods", choices).unwrap_or_else(|error| panic!("{error:?}"));
        Arc::new(library)
    }

    fn painter(library: &Arc<ContentLibrary>) -> PortraitPainter {
        let graphics = tested_graphics::graphics().unwrap_or_else(|error| panic!("{error}"));
        PortraitPainter::new(graphics, Arc::clone(library))
    }

    /// What it takes to paint each borg that poses.
    fn orders(library: &ContentLibrary) -> Vec<PortraitOrder> {
        let mut orders = Vec::new();
        for (scene, pieces) in subjects(library) {
            let icons = library.assets.decode(&scene);
            let icons: Arc<SceneFile> = Arc::new(icons.unwrap_or_else(|error| panic!("{error}")));
            orders.extend(pieces.into_iter().map(|(piece, subject)| PortraitOrder {
                icon: PictureReference {
                    scene: scene.clone(),
                    piece,
                },
                scene: Arc::clone(&icons),
                subject,
            }));
        }
        orders
    }

    #[test]
    fn every_borg_that_poses_can_be_painted() {
        for disc in discs() {
            let library = library_of(&disc);
            let mut painter = painter(&library);
            let mut failures = Vec::new();
            for order in orders(&library) {
                if let Err(error) = painter.paint(&order) {
                    failures.push(format!("{}: {error}", order.subject.borg.borg));
                }
            }
            assert!(failures.is_empty(), "{}: {failures:#?}", disc.display());
        }
    }

    #[test]
    fn what_hangs_from_a_borg_feels_its_speed() {
        for disc in discs() {
            let library = library_of(&disc);
            let mut painter = painter(&library);
            let mut orders = orders(&library).into_iter();
            let moving = orders.find(|order| order.subject.borg.borg.as_str() == SCARFED);
            let moving = moving.expect("a borg that poses");
            let mut subject = PortraitSubject::clone(&moving.subject);
            subject.pose.speed = [0.0; 2];
            let still = PortraitOrder {
                subject: Arc::new(subject),
                ..moving.clone()
            };
            let [moving, still] = [moving, still].map(|order| {
                let model = painter.paint(&order).unwrap_or_else(|error| panic!("{error}"));
                model.expect("a picture").textures
            });
            assert!(moving != still, "{}", disc.display());
        }
    }
}
