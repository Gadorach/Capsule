use crate::battle::BattleView;
use crate::screen::ScreenView;

/// What is on the screen.
#[derive(Debug)]
pub(super) enum Activity {
    Screen(Box<ScreenView>),
    Battle {
        view: Box<BattleView>,
        /// The screen over the battle, if the battle comes from a screen.
        overlay: Option<Box<ScreenView>>,
    },
}

impl Activity {
    /// The screen that answers the buttons, if there is one.
    pub(super) fn screen(&self) -> Option<&ScreenView> {
        match self {
            Self::Screen(screen) => Some(screen),
            Self::Battle { overlay, .. } => overlay.as_deref(),
        }
    }

    /// The screen that answers the buttons, if there is one, to change what it shows.
    pub(super) fn screen_mut(&mut self) -> Option<&mut ScreenView> {
        match self {
            Self::Screen(screen) => Some(screen),
            Self::Battle { overlay, .. } => overlay.as_deref_mut(),
        }
    }
}
