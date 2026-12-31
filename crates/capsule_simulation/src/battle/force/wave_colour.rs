/// How the units of a wave get their colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::battle) enum WaveColour {
    /// The first colour of the borg, for the units that are there at the start.
    Usual,
    /// A colour of the draws of the plan.
    Drawn,
}
