use std::time::Instant;

use capsule_screen::input::{PORT_COUNT, ScreenButton};
use winit::event::{ElementState, KeyEvent, MouseButton};
use winit::keyboard::PhysicalKey;

use super::bindings::{
    BattleControl, BindingChange, BindingDevice, BindingsError, BindingsFile, BoundKey, Control,
    ControlBindings, KeyPress,
};
use super::gamepad::Gamepads;
use super::keys::{HeldKeys, KeyNames};
use super::{ControlPorts, ControlSheet, ControlState, MenuPresses};

/// What the players ask of the window itself since the last picture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowRequests {
    /// Open or close the menu.
    pub menu: bool,
    /// Cover the display, or go back to a window.
    pub full_screen: bool,
    /// Use the menu, with a gamepad.
    pub presses: Vec<ScreenButton>,
}

/// The keyboard, the mouse and the gamepads.
#[derive(Debug)]
pub struct Controls {
    file: BindingsFile,
    bindings: ControlBindings,
    held: HeldKeys,
    key_names: KeyNames,
    gamepads: Gamepads,
    /// The devices that are there.
    devices: Vec<BindingDevice>,
    /// The device used last.
    device: BindingDevice,
    /// The last key that has been pressed since the last picture.
    press: Option<KeyPress>,
    menu_presses: MenuPresses,
    requests: WindowRequests,
}

impl Controls {
    /// Starts to listen.
    ///
    /// # Errors
    /// Fails when the file of the bindings is not valid.
    pub fn new(file: BindingsFile) -> Result<Self, BindingsError> {
        let bindings = file.bindings()?;
        Ok(Self {
            gamepads: Gamepads::new(&bindings.gamepad),
            file,
            bindings,
            held: HeldKeys::default(),
            key_names: KeyNames::default(),
            devices: vec![BindingDevice::Keyboard],
            device: BindingDevice::Keyboard,
            press: None,
            menu_presses: MenuPresses::default(),
            requests: WindowRequests::default(),
        })
    }

    /// Follows a key, which is only told to the menus when they take it.
    pub fn on_key(&mut self, event: &KeyEvent, is_taken: bool, now: Instant) {
        let PhysicalKey::Code(key) = event.physical_key else {
            return;
        };
        self.key_names.learn(key, &event.logical_key);
        let is_down = event.state == ElementState::Pressed;
        if is_down && !event.repeat {
            self.press(BindingDevice::Keyboard, BoundKey::Key(key), is_taken);
        }
        if !is_taken || !is_down {
            self.held
                .follow(BoundKey::Key(key), is_down, now, &self.bindings.key_tilt);
        }
    }

    /// Follows a button of the mouse, which is only told to the menus when they take it.
    pub fn on_mouse(&mut self, button: MouseButton, state: ElementState, is_taken: bool, now: Instant) {
        let is_down = state == ElementState::Pressed;
        if is_down {
            self.press(BindingDevice::Keyboard, BoundKey::Mouse(button), is_taken);
        }
        if !is_taken || !is_down {
            self.held
                .follow(BoundKey::Mouse(button), is_down, now, &self.bindings.key_tilt);
        }
    }

    fn press(&mut self, device: BindingDevice, key: BoundKey, is_taken: bool) {
        if !is_taken {
            let asks = |control| {
                let keys = self.bindings.keys(&device, Control::Battle(control));
                keys.contains(&key)
            };
            self.requests.menu |= asks(BattleControl::Menu);
            self.requests.full_screen |= asks(BattleControl::FullScreen);
        }
        self.device.clone_from(&device);
        self.press = Some(KeyPress { device, key });
    }

    /// Follows whether the window is the one in use.
    pub fn focus(&mut self, is_focused: bool) {
        self.gamepads.hear(is_focused);
        if !is_focused {
            self.release_all();
        }
    }

    /// Forgets the keys and the buttons that are down, whose release goes elsewhere.
    pub fn release_all(&mut self) {
        self.held.release();
        self.gamepads.release();
    }

    /// Follows the gamepads, and tells what has been asked of the window since the last call.
    pub fn update(&mut self, now: Instant) -> WindowRequests {
        for press in self.gamepads.update(&self.bindings.gamepad) {
            self.press(press.device, press.key, false);
        }
        let families = self.gamepads.families().into_iter().map(str::to_owned);
        let devices = [BindingDevice::Keyboard].into_iter();
        self.devices = devices.chain(families.map(BindingDevice::Gamepad)).collect();
        if !self.devices.contains(&self.device) {
            self.device = BindingDevice::Keyboard;
        }
        let states = self.gamepads.states(&self.bindings.gamepad).into_iter();
        let together = states.fold(ControlState::default(), |together, (_, state)| together.or(state));
        self.requests.presses = self.menu_presses.follow(together.screen_input().buttons, now);
        std::mem::take(&mut self.requests)
    }

    /// What the players ask for.
    pub fn state(&self, now: Instant) -> ControlPorts {
        let mut ports = ControlPorts::default();
        let keyboard = (
            self.gamepads.keyboard_port(),
            self.held.state(&self.bindings, now),
        );
        let gamepads = self.gamepads.states(&self.bindings.gamepad);
        for (port, state) in gamepads.into_iter().chain([keyboard]) {
            if let Some(port) = ports.plug(port) {
                *port = port.or(state);
            }
        }
        ports
    }

    /// What the menus know of the keys.
    pub fn sheet(&self) -> ControlSheet<'_> {
        ControlSheet {
            bindings: &self.bindings,
            key_names: &self.key_names,
            devices: &self.devices,
            device: &self.device,
            adapter_trouble: self.gamepads.adapter_trouble(),
            press: self.press.as_ref(),
        }
    }

    /// Forgets the last press, once the menus have seen it.
    pub fn end_picture(&mut self) {
        self.press = None;
    }

    /// Changes the keys, for the next starts as well.
    ///
    /// # Errors
    /// Fails when the file of the player cannot be written, the keys staying the same.
    pub fn change(&mut self, change: &BindingChange) -> Result<(), BindingsError> {
        self.bindings = self.file.change(change)?;
        Ok(())
    }

    /// Makes the gamepads of the given players vibrate, and stops the others.
    pub fn shake(&mut self, shaken: [bool; PORT_COUNT]) {
        self.gamepads.shake(shaken);
    }
}
