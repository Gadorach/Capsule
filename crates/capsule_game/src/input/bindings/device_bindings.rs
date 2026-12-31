use std::collections::BTreeMap;

use capsule_screen::input::ScreenButton;
use serde::Deserialize;

use super::{BattleControl, Control};

/// The keys of a device, by what they do.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(bound(deserialize = "Key: Deserialize<'de>"))]
pub struct DeviceBindings<Key> {
    /// Those of a battle and of the window.
    #[serde(flatten)]
    battle: BTreeMap<BattleControl, Vec<Key>>,
    /// Those of the screens, in addition to the directions of the battle.
    #[serde(default = "BTreeMap::new")]
    screen: BTreeMap<ScreenButton, Vec<Key>>,
}

impl<Key> DeviceBindings<Key> {
    /// The keys of a control, or nothing when the device does not say.
    pub fn keys(&self, control: Control) -> Option<&[Key]> {
        let keys = match control {
            Control::Battle(control) => self.battle.get(&control),
            Control::Screen(button) => self.screen.get(&button),
        };
        keys.map(Vec::as_slice)
    }
}
