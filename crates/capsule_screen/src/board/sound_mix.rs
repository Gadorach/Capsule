/// How the player wants to hear the game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundMix {
    /// How loud the music is, from 0 to 1.
    pub music: f32,
    /// How loud the short sounds are, from 0 to 1.
    pub effects: f32,
    /// How loud those who speak are, from 0 to 1.
    pub voices: f32,
    /// Whether both sides give the same sound.
    pub is_mono: bool,
}
