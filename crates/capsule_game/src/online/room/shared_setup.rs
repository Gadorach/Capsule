use std::sync::Arc;

use anyhow::Context as _;
use capsule_content::library::{ContentLibrary, ContentPaths, SharedContent};
use capsule_content::modification::{CarriedModification, ContentChoices};
use capsule_render::model::ModelStore;

use crate::activity::{GameSession, SessionSetup};
use crate::online::shared::VoiceLengths;

/// What a game that a party plays is made with.
#[derive(Debug)]
pub struct SharedSetup {
    /// What it starts with, as this computer has it.
    pub(super) setup: SessionSetup,
    /// What is the same for everybody, whatever the texts and the disc of each player.
    pub(super) shared: SharedContent,
    /// The mods and the additions that everybody plays with.
    pub(super) choices: ContentChoices,
    /// The mods in memory of everybody, in the order they are loaded.
    pub(super) carried: Vec<Arc<CarriedModification>>,
    /// How long the voices last for everybody, who may not all hear the same ones.
    pub(super) voices: VoiceLengths,
}

impl SharedSetup {
    /// Makes the game, whose content is read again.
    ///
    /// # Errors
    /// Fails when the content cannot be read or when the game cannot start.
    pub fn start(self, store: ModelStore) -> anyhow::Result<GameSession> {
        let Self {
            mut setup,
            shared,
            choices,
            carried,
            voices,
        } = self;
        let own = &setup.library.paths;
        let paths = ContentPaths {
            shared: Some(shared),
            choices,
            carried,
            ..own.clone()
        };
        let mut library = ContentLibrary::load(&paths).context("the content that everybody has")?;
        voices.give(&mut library);
        setup.library = Arc::new(library);
        Ok(GameSession::new(setup, store)?)
    }
}
