use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use capsule_disc::executable::Address;
use serde::Deserialize;

use super::{LanguageArchive, NameSource, PhraseSource, RegionTables, TextListSource};
use crate::definition::common::DefinitionId;
use crate::import::audio::AudioTables;
use crate::import::binding::ProjectileFormat;
use crate::import::campaign::CampaignTables;
use crate::import::damage_tables::DamageTables;
use crate::import::jet::JetTables;
use crate::import::level_tables::LevelTables;
use crate::import::mind::MindTables;
use crate::import::trail::TrailTables;
use crate::import::unit_sounds::UnitSoundTables;
use crate::import::{ImportError, LetterGridSource};
use crate::layer::typed_text;

const PROFILE_EXTENSION: &str = "toml";

/// Where a version of the game keeps its tables.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionProfile {
    /// Identifier of the disc.
    pub game_id: String,
    /// Expected SHA-256 of the DOL header and sections when the profile requires a specific build.
    pub executable_sha256: Option<String>,
    /// Archive that holds the assets.
    pub archive: String,
    /// Archive that holds the assets of each language, the first one being used for the languages it lacks.
    #[serde(default)]
    pub language_archives: Vec<LanguageArchive>,
    /// Addresses of the tables.
    pub tables: RegionTables,
    /// Share of its usual width that a letter of a text takes.
    #[serde(default = "usual_letter_width")]
    pub letter_width: f32,
    /// Where the names of the borgs are, by language.
    pub names: BTreeMap<String, NameSource>,
    /// Lists of texts the scripts show, by the identifier of the table they become.
    #[serde(default)]
    pub texts: BTreeMap<DefinitionId, TextListSource>,
    /// Texts that are in no list of the disc, by the identifier of the table they become, then by language.
    #[serde(default)]
    pub phrases: BTreeMap<DefinitionId, BTreeMap<String, PhraseSource>>,
    /// Grids of letters a player writes with, by the identifier of the table their rows become.
    #[serde(default)]
    pub letter_grids: BTreeMap<DefinitionId, LetterGridSource>,
    /// Tables that place things on the screens, by the identifier of the table they become.
    #[serde(default)]
    pub layouts: BTreeMap<String, Address>,
    /// Tables of what the levels of some conditions change.
    pub levels: LevelTables,
    /// Tables of what changes the damage of the hits.
    pub damage: DamageTables,
    /// Where the campaign is.
    pub campaign: CampaignTables,
    /// Where what the machine plays with is.
    pub minds: MindTables,
    /// Where what is heard is.
    pub audio: AudioTables,
    /// Where what the units are heard doing is.
    pub unit_sounds: UnitSoundTables,
    /// Where the jets of the bodies are.
    pub jets: JetTables,
    /// Where the trails of the weapons are.
    pub trails: TrailTables,
    /// Number of families of borgs.
    pub family_count: u32,
    /// Tables of what the borgs shoot.
    pub projectile_tables: BTreeMap<ProjectileFormat, Address>,
    /// Tables of what the borgs shoot and of their parts whose layout is in the content, by the name it gives them.
    #[serde(default)]
    pub layout_tables: BTreeMap<String, Address>,
    /// Tables of what is only seen in a battle, by the name the content gives them.
    #[serde(default)]
    pub effect_tables: BTreeMap<String, Address>,
}

const fn usual_letter_width() -> f32 {
    1.0
}

impl RegionProfile {
    /// The language of the disc a player reads, or nothing for a disc that has a single one.
    #[must_use]
    pub fn language(&self, languages: &[String]) -> Option<&LanguageArchive> {
        LanguageArchive::best(&self.language_archives, languages)
    }

    /// Archives to use for a player, the one with the texts coming first.
    pub fn archives(&self, languages: &[String]) -> impl Iterator<Item = &str> {
        self.language(languages)
            .map(|texts| texts.archive.as_str())
            .into_iter()
            .chain([self.archive.as_str()])
    }

    /// Finds the profile of a disc in a folder.
    ///
    /// # Errors
    /// Fails when a profile is unreadable or not valid, or when none matches the disc.
    pub fn find(folder: &Path, game_id: &str) -> Result<Self, ImportError> {
        let unreadable = |path: &Path, source| ImportError::Unreadable {
            path: path.to_owned(),
            source,
        };
        let mut known = Vec::new();
        for entry in fs::read_dir(folder).map_err(|source| unreadable(folder, source))? {
            let path = entry.map_err(|source| unreadable(folder, source))?.path();
            if path.extension() != Some(OsStr::new(PROFILE_EXTENSION)) {
                continue;
            }
            let text = fs::read_to_string(&path).map_err(|source| unreadable(&path, source))?;
            let profile: Self = typed_text(&text).map_err(|source| ImportError::InvalidFile {
                path,
                source: Box::new(source),
            })?;
            if profile.game_id == game_id {
                return Ok(profile);
            }
            known.push(profile.game_id);
        }
        known.sort();
        Err(ImportError::UnknownDisc {
            game_id: game_id.to_owned(),
            known,
        })
    }
}
