use super::PendingSound;

/// Something someone says.
#[derive(Debug)]
pub struct Speech {
    /// Position of the voice, among those that can be heard together.
    pub channel: usize,
    /// The recording.
    pub sound: PendingSound,
    /// How loud it is, from 0 to 1.
    pub volume: f32,
}
