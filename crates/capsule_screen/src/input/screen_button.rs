use std::str::FromStr;

use serde::Deserialize;
use thiserror::Error;

/// What the player can ask a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenButton {
    /// Accept.
    Confirm,
    /// Go back.
    Cancel,
    /// Start.
    Start,
    /// First extra action of a screen.
    Extra,
    /// Second extra action of a screen.
    Other,
    /// Go to the previous page.
    Previous,
    /// Go to the next page.
    Next,
    /// Show more about something.
    Detail,
    /// Go up.
    Up,
    /// Go down.
    Down,
    /// Go to the left.
    Left,
    /// Go to the right.
    Right,
    /// Go up with the cross only, whatever the stick does.
    CrossUp,
    /// Go down with the cross only, whatever the stick does.
    CrossDown,
    /// Go to the left with the cross only, whatever the stick does.
    CrossLeft,
    /// Go to the right with the cross only, whatever the stick does.
    CrossRight,
    /// Look from higher.
    ViewUp,
    /// Look from lower.
    ViewDown,
    /// Turn the view to the left.
    ViewLeft,
    /// Turn the view to the right.
    ViewRight,
}

/// The text is not the name of a button.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not one of: {names}", names = ScreenButton::NAMES.map(|(name, _)| name).join(", "))]
pub struct UnknownButton {
    /// The rejected text.
    pub text: String,
}

impl ScreenButton {
    /// Every button with its name.
    pub const NAMES: [(&'static str, Self); 20] = [
        ("confirm", Self::Confirm),
        ("cancel", Self::Cancel),
        ("start", Self::Start),
        ("extra", Self::Extra),
        ("other", Self::Other),
        ("previous", Self::Previous),
        ("next", Self::Next),
        ("detail", Self::Detail),
        ("up", Self::Up),
        ("down", Self::Down),
        ("left", Self::Left),
        ("right", Self::Right),
        ("cross_up", Self::CrossUp),
        ("cross_down", Self::CrossDown),
        ("cross_left", Self::CrossLeft),
        ("cross_right", Self::CrossRight),
        ("view_up", Self::ViewUp),
        ("view_down", Self::ViewDown),
        ("view_left", Self::ViewLeft),
        ("view_right", Self::ViewRight),
    ];
}

impl FromStr for ScreenButton {
    type Err = UnknownButton;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::NAMES
            .into_iter()
            .find_map(|(name, button)| (name == text).then_some(button))
            .ok_or_else(|| UnknownButton {
                text: text.to_owned(),
            })
    }
}
