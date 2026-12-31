//! What the player reads about the music.

use capsule_content::definition::audio::{RecordingDefinition, SoundName};
use capsule_content::definition::common::DefinitionId;

/// How the scripts name a music.
pub fn music_name(id: &DefinitionId, music: &RecordingDefinition) -> SoundName {
    let named = || SoundName::Named(id.to_string());
    music.number.map_or_else(named, SoundName::Number)
}

/// What the player reads about a music.
pub fn music_label(id: &DefinitionId, music: &RecordingDefinition) -> String {
    let named = || id.to_string();
    music.number.map_or_else(named, |number| number.to_string())
}
