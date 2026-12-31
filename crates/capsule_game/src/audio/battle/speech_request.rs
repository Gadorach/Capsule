use super::UnitSpeaker;

/// An occasion for a unit to speak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechRequest {
    /// Position in the battle of the unit.
    pub unit: usize,
    /// Who can speak.
    pub speaker: UnitSpeaker,
    /// Name of the occasion.
    pub occasion: String,
    /// Position of what is said among the lines of the occasion, or nothing for any of them.
    pub variant: Option<usize>,
}
