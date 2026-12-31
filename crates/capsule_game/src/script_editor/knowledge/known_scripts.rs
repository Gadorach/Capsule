use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, ScreenDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_screen::player::EditedScripts;

use crate::script_editor::document::ScriptDocument;

/// The scripts as they are now: those that are open, then those that are saved, then those the game has read.
#[derive(Debug, Clone, Copy)]
pub struct KnownScripts<'a> {
    /// What the game has read.
    pub library: &'a ContentLibrary,
    /// The scripts that have been saved since.
    pub edited: &'a EditedScripts,
    /// The scripts that are open.
    pub documents: &'a [ScriptDocument],
}

impl<'a> KnownScripts<'a> {
    /// The text of a script.
    pub fn text(&self, key: &DefinitionKey) -> Option<&'a str> {
        let read = || match key.kind {
            DefinitionKind::Screen => self.library.screens.get(&key.id).map(|screen| &screen.script),
            DefinitionKind::Mind => self.library.minds.get(&key.id).map(|mind| &mind.script),
            _ => self.library.scripts.get(&key.id).map(|shared| &shared.script),
        };
        let saved = || match key.kind {
            DefinitionKind::Screen => self.edited.screens.get(&key.id)?.script.as_ref(),
            DefinitionKind::Mind => None,
            _ => self.edited.shared.get(&key.id),
        };
        let open = self.document(key).map(|document| &document.text);
        open.or_else(saved).or_else(read).map(String::as_str)
    }

    /// The screens that a script is a part of.
    pub fn screens(
        self,
        key: &DefinitionKey,
    ) -> impl Iterator<Item = (&'a DefinitionId, &'a ScreenDefinition)> + use<'a> {
        let key = key.clone();
        let screens = self.library.screens.iter();
        screens.filter(move |(id, _)| self.has_part(DefinitionKind::Screen, id, &key))
    }

    /// The minds of the machine that a script is a part of.
    fn minds(self, key: &DefinitionKey) -> impl Iterator<Item = &'a DefinitionId> + use<'a> {
        let key = key.clone();
        let minds = self.library.minds.keys();
        minds.filter(move |id| self.has_part(DefinitionKind::Mind, id, &key))
    }

    /// The screens and the minds that a script is a part of.
    pub fn users(self, key: &DefinitionKey) -> impl Iterator<Item = DefinitionKey> + use<'a> {
        let screens = self.screens(key).map(|(id, _)| (DefinitionKind::Screen, id));
        let minds = self.minds(key).map(|id| (DefinitionKind::Mind, id));
        screens
            .chain(minds)
            .map(|(kind, id)| DefinitionKey { kind, id: id.clone() })
    }

    /// Whether a script is the one of a screen or of a mind, or a shared one that it uses.
    fn has_part(self, kind: DefinitionKind, id: &DefinitionId, key: &DefinitionKey) -> bool {
        if key.kind == DefinitionKind::Script {
            self.uses(&DefinitionKey { kind, id: id.clone() })
                .contains(&key.id)
        } else {
            key.kind == kind && key.id == *id
        }
    }

    /// The shared scripts that go with a script: those it uses, or those used with it.
    pub fn shared(&self, key: &DefinitionKey) -> Vec<DefinitionId> {
        let mut shared = Vec::new();
        for user in self.users(key) {
            for script in self.uses(&user) {
                let is_itself = key.kind == DefinitionKind::Script && script == key.id;
                if !is_itself && !shared.contains(&script) {
                    shared.push(script);
                }
            }
        }
        shared
    }

    /// Whether only the minds of the machine have a script.
    pub fn is_of_minds(&self, key: &DefinitionKey) -> bool {
        self.minds(key).next().is_some() && self.screens(key).next().is_none()
    }

    /// The shared scripts that a screen or a mind uses.
    fn uses(&self, user: &DefinitionKey) -> Vec<DefinitionId> {
        if let Some(document) = self.document(user) {
            return document.uses().cloned().collect();
        }
        let uses = match user.kind {
            DefinitionKind::Mind => self.library.minds.get(&user.id).map(|mind| &mind.uses),
            _ => {
                let saved = self.edited.screens.get(&user.id);
                let saved = saved.and_then(|screen| screen.uses.as_ref());
                let read = || self.library.screens.get(&user.id).map(|screen| &screen.uses);
                saved.or_else(read)
            }
        };
        uses.cloned().unwrap_or_default()
    }

    /// A script, if it is open.
    pub fn document(&self, key: &DefinitionKey) -> Option<&'a ScriptDocument> {
        self.documents.iter().find(|document| document.key == *key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tested_discs::{discs, library};

    fn key(kind: DefinitionKind, id: &str) -> DefinitionKey {
        DefinitionKey {
            kind,
            id: id.parse().expect("a name"),
        }
    }

    #[test]
    fn the_scripts_of_a_mind_go_together() {
        for disc in discs() {
            let library = library(&disc).expect("the disc is supported");
            let scripts = KnownScripts {
                library: &library,
                edited: &EditedScripts::default(),
                documents: &[],
            };
            let mind = key(DefinitionKind::Mind, "fighter");
            let targets = key(DefinitionKind::Script, "mind_targets");
            let mut together = scripts.shared(&mind);
            assert_eq!(together, library.minds[&mind.id].uses);
            assert!(scripts.is_of_minds(&mind) && scripts.is_of_minds(&targets));
            assert_eq!(scripts.users(&targets).collect::<Vec<_>>(), [mind]);
            together.retain(|script| *script != targets.id);
            assert_eq!(scripts.shared(&targets), together);

            let title = key(DefinitionKind::Screen, "title");
            assert!(!scripts.is_of_minds(&title));
            let users: Vec<_> = scripts.users(&title).collect();
            assert_eq!(users, [title]);
        }
    }
}
