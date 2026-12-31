use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use rhai::{Dynamic, EvalAltResult, Map};
use toml::Table;

use crate::activity::FirstActivity;

/// A screen that shows something of a content.
#[derive(Debug, Clone)]
pub struct PreviewSubject {
    /// The game with this content.
    pub library: Arc<ContentLibrary>,
    /// The screen.
    pub screen: DefinitionId,
    /// What the screen is given.
    pub arguments: Table,
}

impl PreviewSubject {
    /// What the game starts with to show it.
    ///
    /// # Errors
    /// Fails when the scripts have no value for one of the arguments.
    pub fn first(&self) -> Result<FirstActivity, Box<EvalAltResult>> {
        let arguments = rhai::serde::to_dynamic(&self.arguments)?;
        Ok(FirstActivity::Screen {
            screen: self.screen.clone(),
            arguments: Dynamic::try_cast::<Map>(arguments).unwrap_or_default(),
        })
    }
}

impl PartialEq for PreviewSubject {
    fn eq(&self, other: &Self) -> bool {
        let is_same_game = Arc::ptr_eq(&self.library, &other.library);
        is_same_game && self.screen == other.screen && self.arguments == other.arguments
    }
}
