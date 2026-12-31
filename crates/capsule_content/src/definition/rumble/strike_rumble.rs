use serde::{Deserialize, Serialize};

/// How strongly the player who receives a strike feels it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrikeRumble {
    /// Hardly, as for a strike that changes the state of its victim.
    Light,
    /// As most strikes.
    #[default]
    Usual,
    /// More than the others.
    Strong,
}

impl StrikeRumble {
    /// Whether it is the usual one, which the definitions do not say.
    #[must_use]
    pub fn is_usual(&self) -> bool {
        *self == Self::Usual
    }

    /// Its name in the scripts.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Usual => "usual",
            Self::Strong => "strong",
        }
    }
}
