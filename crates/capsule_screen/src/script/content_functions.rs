use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::{ContentChoices, ModificationManifest};
use capsule_script::engine::DescribedFunctions as _;
use rhai::serde::{from_dynamic, to_dynamic};
use rhai::{Dynamic, Engine, Map};
use serde::Serialize;

use super::ScreenState;
use super::failure::{Outcome, failure};
use crate::board::Shared;
use crate::player::ScreenRequest;

/// A mod, as the scripts see it.
#[derive(Debug, Serialize)]
struct SeenModification<'a> {
    id: &'a DefinitionId,
    name: &'a str,
    version: &'a str,
    is_on: bool,
    requires: &'a [DefinitionId],
    conflicts: &'a [DefinitionId],
}

impl<'a> SeenModification<'a> {
    fn new(manifest: &'a ModificationManifest, is_on: bool, languages: &[String]) -> Self {
        Self {
            id: &manifest.id,
            name: manifest.name.in_languages(languages.iter().map(String::as_str)),
            version: &manifest.version,
            is_on,
            requires: &manifest.requires,
            conflicts: &manifest.conflicts,
        }
    }
}

/// Gives the scripts what the mods bring, and what they need to turn the mods and the additions on and off.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_get(
            "additions",
            "Whether each addition is on, by its identifier.",
            |screen: &mut Shared<ScreenState>| to_dynamic(screen.lock().shelf.library().additions_on()),
        )
        .describe_get(
            "modifications",
            "Every mod of the player: `id`, `name`, `version`, `is_on`, `requires` and `conflicts`.",
            |screen: &mut Shared<ScreenState>| modifications(screen),
        )
        .describe_get(
            "prizes",
            "The borgs that the player receives as soon as they are there, once each, such as those a tournament gives.\nThere is none in a game that other computers play too.",
            |screen: &mut Shared<ScreenState>| to_dynamic(&screen.lock().prizes),
        )
        .describe_fn(
            "reload",
            ["screen", "choices", "next", "arguments"],
            "Loads the game again with other mods and additions, then opens a screen.",
            |screen: &mut Shared<ScreenState>, choices: Dynamic, name: &str, arguments: Map| {
                reload(screen, &choices, name, arguments)
            },
        );
}

/// Every mod that the player turns on or off, by its displayed name.
fn modifications(screen: &Shared<ScreenState>) -> Outcome<Dynamic> {
    let state = screen.lock();
    let library = state.shelf.library();
    let (set, languages) = (&library.modifications, &library.languages);
    let loaded = set.loaded.iter().map(|one| (one, true));
    let known = loaded.chain(set.idle.iter().map(|one| (one, false)));
    let mut modifications: Vec<_> = known
        .filter(|(one, _)| one.is_choice())
        .map(|(one, is_on)| SeenModification::new(&one.manifest, is_on, languages))
        .collect();
    modifications.sort_by_key(|modification| (modification.name, modification.id));
    to_dynamic(modifications)
}

/// Asks for the content to be loaded again with other choices, then for a screen.
fn reload(screen: &Shared<ScreenState>, choices: &Dynamic, name: &str, arguments: Map) -> Outcome<()> {
    let choices: ContentChoices = from_dynamic(choices)?;
    let next: DefinitionId = name.parse().map_err(failure)?;
    screen.lock().request = Some(ScreenRequest::Reload {
        choices,
        screen: next,
        arguments,
    });
    Ok(())
}
