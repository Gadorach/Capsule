/// Something someone is about to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceOrder {
    /// Who speaks, or nothing when nobody does.
    pub speaker: Option<usize>,
    /// What can cut it: something with a higher priority.
    pub priority: u32,
    /// Ticks it lasts, or nothing when it goes on until something cuts it.
    pub ticks: Option<u32>,
}
