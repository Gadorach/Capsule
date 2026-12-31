use std::path::PathBuf;

use egui::{Event, Modifiers};

use crate::free_view::ViewKey;
use crate::input::ControlPorts;

/// What the player does during a picture.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GesturePicture {
    /// The keys that are held.
    pub modifiers: Modifiers,
    /// What the interface receives.
    pub events: Vec<Event>,
    /// The key of the keypad that is pressed.
    pub keypad: Option<ViewKey>,
    /// What the players hold on their controllers.
    pub held: ControlPorts,
    /// Whether the menu is asked for.
    pub asks_menu: bool,
    /// The file that is chosen for what the editor has asked last.
    pub file: Option<PathBuf>,
}
