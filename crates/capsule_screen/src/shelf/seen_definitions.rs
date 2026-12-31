use std::collections::HashMap;
use std::sync::Arc;

use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use rhai::{Dynamic, EvalAltResult};
use thiserror::Error;

use crate::board::Shared;

/// The definitions the scripts of a screen have read, as they see them.
///
/// The scripts read them without any copy, which only one thread can do at once: each screen has its own.
#[derive(Debug, Clone)]
pub(crate) struct SeenDefinitions {
    library: Arc<ContentLibrary>,
    seen: Shared<HashMap<DefinitionKey, Dynamic>>,
}

/// The definition cannot be given to the scripts.
#[derive(Debug, Error)]
#[error("cannot give the definition `{key}` to the scripts")]
pub(crate) struct UnseenDefinition {
    /// The definition.
    key: DefinitionKey,
    /// The failure.
    #[source]
    source: Box<EvalAltResult>,
}

impl SeenDefinitions {
    /// Nothing has been read yet.
    pub(crate) fn new(library: Arc<ContentLibrary>) -> Self {
        Self {
            library,
            seen: Shared::default(),
        }
    }

    /// The content the definitions come from.
    pub(crate) const fn library(&self) -> &Arc<ContentLibrary> {
        &self.library
    }

    /// A definition, if it exists.
    ///
    /// # Errors
    /// Fails when a script has no type for one of its values.
    pub(crate) fn get(&self, key: &DefinitionKey) -> Result<Option<Dynamic>, UnseenDefinition> {
        if let Some(definition) = self.seen.lock().get(key) {
            return Ok(Some(definition.clone()));
        }
        let Some(definition) = self.library.tables.definitions().get(key) else {
            return Ok(None);
        };
        let seen = rhai::serde::to_dynamic(&definition.table).map_err(|source| UnseenDefinition {
            key: key.clone(),
            source,
        })?;
        let seen = seen.into_shared();
        self.seen.lock().insert(key.clone(), seen.clone());
        Ok(Some(seen))
    }
}
