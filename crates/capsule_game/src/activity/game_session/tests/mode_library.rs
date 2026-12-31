//! What the game knows with the mod that brings the modes, which is off until a player wants it.

use std::collections::BTreeMap;
use std::path::Path;

use capsule_content::definition::DefinitionKind;
use capsule_content::layer::{DefinitionKey, Layer};
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;

use crate::tested_discs::library_with;

const MOD: &str = "modes";
/// Hit points of every borg where only what surrounds the battles is looked at.
const FRAIL: u32 = 1;

/// What the game knows with the modes.
pub fn library_of_modes(disc: &Path) -> ContentLibrary {
    let choices = ContentChoices {
        modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
        ..ContentChoices::default()
    };
    library_with(disc, "mods", choices).unwrap_or_else(|error| panic!("{error:?}"))
}

/// Changes the table of a mode.
pub fn change_mode(library: &mut ContentLibrary, mode: &str, changes: toml::Table) {
    let mut layer = Layer::new("changed_mode".to_owned());
    let key = DefinitionKey {
        kind: DefinitionKind::Table,
        id: mode.parse().expect("a valid name"),
    };
    layer.definitions.insert(key, changes);
    library.tables.push(layer).expect("a mode that exists");
}

/// What makes a mode open from the first campaign on.
pub fn opened_at_once() -> toml::Table {
    toml::Table::from_iter([("play".to_owned(), 1.into())])
}

/// Makes every borg fall at the first blow, so that the battles are short.
pub fn make_frail(library: &mut ContentLibrary) {
    for borg in library.borgs.values_mut() {
        borg.health.values_mut().flatten().for_each(|own| *own = FRAIL);
    }
}
