use capsule_content::definition::audio::SoundName;

use super::SoundMix;

/// Something to hear.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundOrder {
    /// A short sound.
    Effect(SoundName),
    /// A piece of music that replaces the current one.
    Music(SoundName),
    /// A piece of music that replaces the current one once it has faded.
    ChangeMusic {
        /// The music.
        music: SoundName,
        /// Ticks the current one takes to fade, then the new one to be fully heard.
        ticks: i64,
    },
    /// A recorded piece that plays once over the music.
    Jingle(SoundName),
    /// Something someone says.
    Voice {
        /// The speaker.
        speaker: SoundName,
        /// The clip.
        clip: SoundName,
        /// Whether the face of the speaker appears.
        shows_face: bool,
    },
    /// An occasion for a unit of the battle to speak.
    Speech {
        /// Position of the unit in the battle.
        unit: usize,
        /// Name of the occasion.
        occasion: String,
        /// Position of what is said among the lines of the occasion, or nothing for any of them.
        variant: Option<usize>,
    },
    /// The end of the music, after the given number of ticks.
    Silence(i64),
    /// The end of every short sound at once, while the voices and the music go on.
    EndSounds,
    /// The end of every voice, which fades for the given number of ticks.
    EndVoices(i64),
    /// The quiet of a pause: the music goes on far away and everything else ends.
    Hush,
    /// The end of the quiet of a pause.
    Unhush,
    /// How the player wants to hear everything from now on.
    Mix(SoundMix),
}
