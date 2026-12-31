use std::sync::Arc;

use capsule_authoring::bench::Workbench;
use capsule_content::layer::Layer;
use capsule_content::library::{ContentLayers, ContentLibrary, ContentPaths, LibraryError};
use tracing::warn;

use super::DraftProblem;
use crate::background::{Pending, Stopped};
use crate::editor::EditedMod;

/// Name of the thread that puts the definitions together.
const CHECKER: &str = "definitions";
/// Seconds without any change before the definitions are checked.
const PATIENCE: f64 = 0.7;

/// Tells whether the game can use the definitions of a mod while they are being changed.
#[derive(Debug, Default)]
pub struct DraftCheck {
    /// The number of changes the definitions had when they were last seen, and since when.
    seen: Option<(u64, f64)>,
    /// The number of changes they had when they were last checked.
    checked: Option<u64>,
    work: Option<Pending<Result<ContentLibrary, LibraryError>>>,
    /// The game with these definitions, as they were the last time it could use them.
    library: Option<Arc<ContentLibrary>>,
    problem: Option<DraftProblem>,
}

impl DraftCheck {
    /// Whether the definitions are being checked.
    pub const fn is_busy(&self) -> bool {
        self.work.is_some()
    }

    /// What prevents the game from using the definitions, if something does.
    pub const fn problem(&self) -> Option<&DraftProblem> {
        self.problem.as_ref()
    }

    /// The game with these definitions, as they were the last time it could use them.
    pub const fn library(&self) -> Option<&Arc<ContentLibrary>> {
        self.library.as_ref()
    }

    /// Forgets which definitions were checked, because others are there, and keeps the game until they are checked.
    pub fn start_again(&mut self) {
        self.seen = None;
        self.checked = None;
        self.work = None;
    }

    /// Checks the definitions at once the first time, then each time they have not changed for a while.
    ///
    /// The `moment` is the time in seconds.
    pub fn follow(&mut self, bench: &Workbench, modification: &EditedMod, paths: &ContentPaths, moment: f64) {
        if let Some(outcome) = self.work.as_ref().and_then(Pending::poll) {
            self.work = None;
            self.receive(outcome);
        }
        let revision = bench.revision();
        let since = match self.seen {
            Some((seen, since)) if seen == revision => since,
            _ => moment,
        };
        self.seen = Some((revision, since));
        let is_known = self.checked == Some(revision);
        let is_quiet = self.checked.is_none() || moment >= since + PATIENCE;
        if is_known || self.work.is_some() || !is_quiet {
            return;
        }
        self.start(bench, modification, paths);
    }

    /// Checks the definitions as they are now, and gives the game with them if it can use them.
    pub fn settle(
        &mut self,
        bench: &Workbench,
        modification: &EditedMod,
        paths: &ContentPaths,
    ) -> Option<&Arc<ContentLibrary>> {
        if let Some(work) = self.work.take() {
            self.receive(work.wait());
        }
        if self.checked != Some(bench.revision()) {
            self.start(bench, modification, paths);
            if let Some(work) = self.work.take() {
                self.receive(work.wait());
            }
        }
        self.library.as_ref().filter(|_| self.problem.is_none())
    }

    fn start(&mut self, bench: &Workbench, modification: &EditedMod, paths: &ContentPaths) {
        self.checked = Some(bench.revision());
        let work = assembly(paths, modification, bench.draft().clone());
        match Pending::start(CHECKER, work) {
            Ok(work) => self.work = Some(work),
            Err(error) => warn!("the definitions are not checked: {error}"),
        }
    }

    fn receive(&mut self, outcome: Result<Result<ContentLibrary, LibraryError>, Stopped>) {
        match outcome {
            Ok(Ok(library)) => {
                self.library = Some(Arc::new(library));
                self.problem = None;
            }
            Ok(Err(error)) => self.problem = Some(DraftProblem::of(&error)),
            Err(error) => warn!("the definitions are not checked: {error}"),
        }
    }
}

/// What makes the game with the definitions that a mod is about to have, the mod being on.
fn assembly(
    paths: &ContentPaths,
    modification: &EditedMod,
    draft: Layer,
) -> impl FnOnce() -> Result<ContentLibrary, LibraryError> + Send + 'static {
    let id = modification.id().clone();
    let mut paths = paths.for_editors();
    paths.choices.modifications.insert(id.clone(), true);
    move || {
        let mut layers = ContentLayers::read(&paths)?;
        layers.redraft(&id, draft);
        ContentLibrary::assemble(layers, &paths)
    }
}
