use super::ExchangeChannel;

/// One movement of a file.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ExchangeMovement {
    /// Names it is known by, the most exact one first.
    pub(crate) names: Vec<String>,
    /// Its first and its last moments, in frames.
    pub(crate) span: [f32; 2],
    /// What it changes.
    pub(crate) channels: Vec<ExchangeChannel>,
}
