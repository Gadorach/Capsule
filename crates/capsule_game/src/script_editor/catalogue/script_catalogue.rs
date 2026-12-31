use std::collections::BTreeMap;

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;

use super::ScriptEntry;
use crate::script_editor::document::{ScriptFiles, ScriptOwner};

/// The kinds of the scripts that can be opened, with the names of their titles.
const KINDS: [(DefinitionKind, &str); 3] = [
    (DefinitionKind::Screen, "screens"),
    (DefinitionKind::Mind, "minds"),
    (DefinitionKind::Script, "shared_scripts"),
];

/// Every script that can be opened.
#[derive(Debug, Clone, Default)]
pub struct ScriptCatalogue {
    /// The scripts of each kind, with the name of its title.
    pub groups: Vec<(&'static str, Vec<ScriptEntry>)>,
}

impl ScriptCatalogue {
    /// Lists the scripts of the game and those of the mods.
    pub fn read(files: &ScriptFiles) -> Self {
        let library = files.library;
        let groups = KINDS.map(|(kind, title)| {
            let ids: Vec<&DefinitionId> = match kind {
                DefinitionKind::Screen => library.screens.keys().collect(),
                DefinitionKind::Mind => library.minds.keys().collect(),
                _ => library.scripts.keys().collect(),
            };
            let ids = ids.into_iter().filter(|id| !library.is_carried(kind, id));
            let game = ids.map(|id| (id.clone(), ScriptOwner::Game));
            let mut owners: BTreeMap<_, _> = game.collect();
            owners.extend(files.owners(kind));
            let entries = owners.into_iter().map(|(id, owner)| ScriptEntry {
                key: DefinitionKey { kind, id },
                owner,
            });
            (title, entries.collect())
        });
        Self {
            groups: groups.into(),
        }
    }

    /// Whether there is a script.
    pub fn has(&self, key: &DefinitionKey) -> bool {
        let mut entries = self.groups.iter().flat_map(|(_, entries)| entries);
        entries.any(|entry| entry.key == *key)
    }
}
