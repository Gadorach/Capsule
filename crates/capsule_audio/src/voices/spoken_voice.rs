/// Something being said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpokenVoice {
    /// Number of the speech, the ones that have started before having smaller numbers.
    pub number: u64,
    /// Position of its voice among those that can be heard together.
    pub channel: usize,
    /// Ticks since it started.
    pub played: u32,
}
