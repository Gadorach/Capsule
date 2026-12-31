use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::LocalisedText;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::{Modification, ModificationRole};
use capsule_network::fingerprint::{Fingerprint, Label};

use super::FingerprintError;
use super::content_digest::ContentDigest;

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Digest of the sources the program is made of, which its build gives.
const SOURCES: u32 = match u32::from_str_radix(env!("CAPSULE_SOURCES"), 16) {
    Ok(sources) => sources,
    Err(_) => panic!("the build gives no digest of the sources"),
};

/// What a game is made of, but for what is only seen or heard.
///
/// # Errors
/// Fails when a file that was read at the start of the game cannot be read any more.
pub fn fingerprint(library: &ContentLibrary) -> Result<Fingerprint, FingerprintError> {
    Ok(Fingerprint {
        version: label(VERSION)?,
        sources: SOURCES,
        disc: label(&format!("{:08x}", disc_digest(library)))?,
        content: content_digest(library)?,
    })
}

/// Sums up what the disc gives to a battle, with what the mods change in it.
///
/// What an edition of the game has of its own is left out: its names, its musics, and what is there by accident.
fn disc_digest(library: &ContentLibrary) -> u32 {
    let mut digest = ContentDigest::default();
    for (id, borg) in &library.borgs {
        let borg = BorgDefinition {
            name: LocalisedText::default(),
            // What only the scripts use comes from the content and from the mods.
            extra: toml::Table::new(),
            ..borg.clone()
        };
        digest.value(&(id, borg));
    }
    for (id, mission) in &library.missions {
        let mut mission = mission.clone();
        mission.battle.music = None;
        digest.value(&(id, mission));
    }
    digest.value(&(&library.stages, &library.obstacles, &library.affinities));
    digest.value(&(&library.events, &library.groups));
    digest.finish()
}

/// Sums up what the game has, with the parts of it that are laid out like mods.
///
/// What each edition changes counts for everybody, since the host may have any of them.
fn content_digest(library: &ContentLibrary) -> Result<u32, FingerprintError> {
    let paths = &library.paths;
    let mut digest = ContentDigest::default();
    digest.value(&library.additions_on());
    digest.definitions(&paths.definitions())?;
    for path in [
        paths.editions(),
        paths.regions(),
        paths.import(),
        paths.imported_borgs(),
    ] {
        digest.files(&path)?;
    }
    let loaded = library.modifications.loaded.iter();
    for part in loaded.filter(|part| part.role != ModificationRole::Added) {
        digest.value(&(&part.manifest.id, modification_digest(part)?));
    }
    Ok(digest.finish())
}

/// Whether a mod changes more than what is seen or heard.
///
/// # Errors
/// Fails when one of its files cannot be read.
pub fn changes_battles(modification: &Modification) -> Result<bool, FingerprintError> {
    Ok(modification_digest(modification)?.is_some())
}

/// Sums up a mod, or gives nothing for one that only changes what is seen or heard.
fn modification_digest(modification: &Modification) -> Result<Option<u32>, FingerprintError> {
    let mut digest = ContentDigest::default();
    let Some(folder) = modification.definitions_folder() else {
        return Ok(None);
    };
    if !digest.definitions(&folder)? {
        return Ok(None);
    }
    if let Some(assets) = modification.assets_folder() {
        // The places of the joints of a model count in a battle.
        digest.files(&assets)?;
    }
    Ok(Some(digest.finish()))
}

fn label(name: &str) -> Result<Label, FingerprintError> {
    name.parse().map_err(|source| FingerprintError::Name {
        name: name.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use capsule_content::modification::ContentChoices;

    use super::*;
    use crate::tested_discs::{discs, library_in};

    #[test]
    fn only_what_changes_a_game_counts() {
        for disc in discs() {
            let of = |languages: &[&str], modifications: &[&str]| {
                let modifications = modifications.iter();
                let choices = ContentChoices {
                    modifications: modifications
                        .map(|id| (id.parse().expect("a name"), true))
                        .collect(),
                    ..ContentChoices::default()
                };
                let library = library_in(&disc, languages, "mods", choices);
                fingerprint(&library.expect("the content")).expect("a fingerprint")
            };
            let plain = of(&["fr"], &[]);
            assert_eq!(plain, of(&["de"], &["high_definition", "discord_presence"]));
            let other = of(&["fr"], &["campaign_coop"]);
            assert_ne!(other.content, plain.content);
        }
    }
}
