use std::collections::BTreeMap;

use serde::Deserialize;

use crate::definition::common::DefinitionId;
use crate::import::unit_sounds::HeldSoundBinding;

/// How the disc becomes what is heard.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioBindings {
    /// Number of pieces of music.
    pub music_count: u32,
    /// Number of pieces of music in each list that luck chooses from, by name.
    pub drawn_musics: BTreeMap<DefinitionId, u32>,
    /// Position of each jingle in the archive of the recordings, which is also its number.
    pub jingles: Vec<u32>,
    /// Number of speakers.
    pub speaker_count: u32,
    /// Occasions to speak in battle, in the order of the disc.
    pub voice_occasions: Vec<String>,
    /// Sounds the units hold, in the order of the disc.
    pub held_sounds: Vec<HeldSoundBinding>,
    /// Files of the short sounds, without their extensions, in the order of the numbers of the sounds.
    pub banks: Vec<String>,
    /// Names of the short sounds whose use is known, by name.
    pub sound_names: BTreeMap<DefinitionId, i64>,
    /// Names of the films, in the order of the disc.
    pub films: Vec<DefinitionId>,
}
