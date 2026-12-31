use serde::{Deserialize, Serialize};

/// When a surface is drawn, those of a scene being drawn in three times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawTurn {
    /// With the opaque surfaces.
    #[default]
    First,
    /// After them, as the surfaces that let see through them and still hide what is behind them.
    Middle,
    /// At the end, as the surfaces that let see through them and hide nothing.
    Last,
}
