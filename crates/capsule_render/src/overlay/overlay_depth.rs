/// What the surfaces of a scene do to what is drawn over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlayDepth {
    /// They hide what is behind them.
    #[default]
    Hidden,
    /// Everything is seen through them.
    Seen,
}
