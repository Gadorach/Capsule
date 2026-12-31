use std::path::PathBuf;

use capsule_audio::stream::LiveSound;
use capsule_screen::board::SoundOrder;

use super::battle::{SpeechRequest, UnitRequest};

/// Something to hear.
#[derive(Debug)]
pub enum SoundRequest {
    /// Something a screen orders.
    Order(SoundOrder),
    /// Something a unit of a battle does.
    Unit(UnitRequest),
    /// An occasion for a unit to speak.
    Speech(SpeechRequest),
    /// Whether the music waits where it is.
    HoldMusic(bool),
    /// The sound of a film, instead of the music.
    Film(LiveSound),
    /// A piece of music of the player, again and again, that replaces the current one.
    MusicFile {
        /// The file.
        file: PathBuf,
        /// Ticks the current one takes to fade, then the new one to be fully heard, or nothing to change at once.
        ticks: Option<i64>,
    },
}

impl From<SoundOrder> for SoundRequest {
    fn from(order: SoundOrder) -> Self {
        Self::Order(order)
    }
}
