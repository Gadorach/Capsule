use capsule_screen::player::ScreenOpening;

use crate::battle::BattleOrder;

/// What to load.
#[derive(Debug, Clone)]
pub(in crate::activity) enum ActivityOrder {
    /// A screen.
    Screen {
        opening: Box<ScreenOpening>,
        /// Whether it comes after a battle, whose end it is told once.
        follows_battle: bool,
    },
    /// A battle, with a screen over it or without any.
    Battle {
        order: Box<BattleOrder>,
        overlay: Option<Box<ScreenOpening>>,
    },
}

impl ActivityOrder {
    /// Loads a screen that does not come after a battle.
    pub(in crate::activity) fn screen(opening: ScreenOpening) -> Self {
        Self::Screen {
            opening: Box::new(opening),
            follows_battle: false,
        }
    }

    /// How the screen that answers the buttons is opened, if there is one.
    pub(in crate::activity) fn opening(&self) -> Option<&ScreenOpening> {
        match self {
            Self::Screen { opening, .. } => Some(opening),
            Self::Battle { overlay, .. } => overlay.as_deref(),
        }
    }

    /// How the screen that answers the buttons is opened, if there is one, to change it.
    pub(in crate::activity) fn opening_mut(&mut self) -> Option<&mut ScreenOpening> {
        match self {
            Self::Screen { opening, .. } => Some(opening),
            Self::Battle { overlay, .. } => overlay.as_deref_mut(),
        }
    }
}
