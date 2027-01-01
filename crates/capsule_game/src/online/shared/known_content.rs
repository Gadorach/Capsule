use anyhow::Context as _;
use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_content::modification::{ContentChoices, Modification, ModificationSet};
use capsule_network::fingerprint::Fingerprint;

use super::{VoiceLengths, shared_choices};
use crate::online::fingerprint::fingerprint;

/// What everybody plays with in the games of several computers, as this computer has it.
#[derive(Debug, Clone)]
pub struct KnownContent {
    /// The mods and the additions.
    pub choices: ContentChoices,
    /// What the game is made of.
    pub fingerprint: Fingerprint,
    /// How long its voices last.
    pub voices: VoiceLengths,
}

impl KnownContent {
    /// Looks at what everybody plays with, next to what the player has, which takes some time.
    ///
    /// The mods in memory are left out, as the server tells which ones a game needs.
    ///
    /// # Errors
    /// Fails when a file cannot be read.
    pub fn of(own: &ContentLibrary) -> anyhow::Result<Self> {
        // Some mods of the player may be left aside for those in memory.
        let found = Modification::find_all(&own.paths.multiplayer(), &own.paths.modifications);
        let known = found.and_then(|found| ModificationSet::choose(found, &own.paths.choices.modifications));
        let choices = shared_choices(&known.context("the mods of the player")?)?;
        let paths = ContentPaths {
            choices: choices.clone(),
            carried: Vec::new(),
            ..own.paths.clone()
        };
        let library = ContentLibrary::load(&paths).context("the content that everybody has")?;
        Ok(Self {
            choices,
            fingerprint: fingerprint(&library).context("what the game is made of")?,
            voices: VoiceLengths::measure(&library, |file| crate::audio::recording_time(&library, file)),
        })
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::common::DefinitionId;

    use super::*;
    use crate::tested_discs::{discs, library_among};
    use crate::tested_prize::{carrying, prize};

    #[test]
    fn the_mods_of_the_player_do_not_count() {
        let id = |id: &str| id.parse::<DefinitionId>().expect("a name");
        for disc in discs() {
            let of = |modifications: &[&str], additions: &[&str], languages: &[&str]| {
                let choices = ContentChoices {
                    modifications: modifications.iter().map(|name| (id(name), true)).collect(),
                    additions: additions.iter().map(|name| (id(name), false)).collect(),
                };
                let folders = ["mods", "server_mods"].map(AsRef::as_ref);
                let library = library_among(&disc, languages, &folders, choices).expect("the content");
                KnownContent::of(&carrying(&library, &[prize()])).expect("the content of everybody")
            };
            let plain = of(&[], &[], &["fr"]);
            let mods = ["g_blue", "campaign_coop", "high_definition"];
            let other = of(&mods, &["borg_switch"], &["de"]);
            assert_eq!(other.fingerprint, plain.fingerprint);
            let is_on = |name: &str| other.choices.modifications.get(&id(name)).copied();
            assert_eq!(is_on("high_definition"), Some(true));
            assert_eq!(is_on("g_blue"), Some(false));
            assert_eq!(is_on("campaign_coop"), Some(true));
            assert_eq!(is_on("giant_battle"), Some(true));
            assert!(other.choices.additions.is_empty());
        }
    }
}
