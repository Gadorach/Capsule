use serde::Deserialize;

use crate::definition::audio::SoundName;

/// What is heard when a script asks something of the program of its borg.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallSound {
    /// A short sound.
    Sound(SoundName),
    /// A sound the borg holds, by its name, which starts again.
    Restarts(String),
}
