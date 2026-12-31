use std::collections::BTreeMap;

use capsule_disc::executable::Address;
use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// Where a version of the game keeps what is heard.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioTables {
    /// Archive that holds the music and the voices.
    pub archive: String,
    /// Position of each piece of music in the archive.
    pub musics: Address,
    /// Lists of music that luck chooses from, by name.
    pub drawn_musics: BTreeMap<DefinitionId, Address>,
    /// Number of the music of the last battle of a course.
    pub final_music: u32,
    /// Clips of each speaker.
    pub voices: Address,
    /// Movements of the mouth of each speaker.
    pub mouths: Address,
    /// Clips each speaker chooses from in battle.
    pub voice_lines: Address,
    /// How often a unit speaks on each occasion.
    pub voice_occasions: Address,
    /// How fast the short sounds fade once they are ended.
    pub release_rates: Address,
    /// Films, which the archive has as well.
    pub films: Address,
}
