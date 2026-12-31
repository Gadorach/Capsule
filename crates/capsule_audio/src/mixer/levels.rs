/// How loud each kind of sound is, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// Everything.
    pub master: f32,
    /// The music.
    pub music: f32,
    /// What the characters say.
    pub voices: f32,
    /// The short sounds.
    pub effects: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            master: 1.0,
            music: 1.0,
            voices: 1.0,
            effects: 1.0,
        }
    }
}
