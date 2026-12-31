use std::array;
use std::collections::HashMap;

use capsule_screen::input::PORT_COUNT;
use gilrs::ev::filter::{Filter as _, Jitter, axis_dpad_to_button};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs, GilrsBuilder};
use glam::Vec2;
use tracing::{debug, info, warn};

use super::super::ControlState;
use super::super::bindings::{BindingDevice, BoundKey, GamepadBindings, KeyPress};
use super::super::device_ports::DevicePorts;
use super::pad::Sticks;
use super::usb::WakeCaller;
use super::{AdapterPads, AdapterTrouble, Motor, Pad, PadEvent, PadId};

/// The gamepads of the players, which come and go while the game runs.
#[derive(Debug)]
pub struct Gamepads {
    /// What the system knows of the gamepads, if it knows them.
    system: Option<Gilrs>,
    /// The controllers of the original, which the system does not know.
    adapter: AdapterPads,
    /// What wakes the gamepads that say nothing on their own, as long as it is kept.
    _wake_caller: Option<WakeCaller>,
    pads: HashMap<PadId, Pad>,
    /// The player each device belongs to.
    ports: DevicePorts<PadId>,
}

impl Gamepads {
    /// Starts to listen, without any gamepad when the system does not offer them.
    pub fn new(bindings: &GamepadBindings) -> Self {
        let system = GilrsBuilder::new()
            .with_default_filters(false)
            .set_update_state(false)
            .add_mappings(&bindings.layouts.join("\n"))
            .build()
            .inspect_err(|error| warn!(%error, "gamepads are not available"))
            .ok();
        let wake_caller = WakeCaller::start(bindings.wake_ups.clone())
            .inspect_err(|error| warn!(%error, "no gamepad can be woken"))
            .ok();
        let adapter = AdapterPads::new(bindings.adapter.clone(), bindings.vibration > 0.0);
        let connected = system.iter().flat_map(Gilrs::gamepads);
        let connected = connected.map(|(id, _)| PadId::System(id));
        let connected: Vec<_> = connected.chain(adapter.places().map(PadId::Adapter)).collect();
        let mut gamepads = Self {
            system,
            adapter,
            _wake_caller: wake_caller,
            pads: HashMap::new(),
            ports: DevicePorts::new(connected.iter().copied()),
        };
        for id in connected {
            gamepads.connect(id, bindings);
        }
        gamepads
    }

    /// Follows the gamepads, and gives the buttons that have been pressed since the last call.
    pub fn update(&mut self, bindings: &GamepadBindings) -> Vec<KeyPress> {
        let mut events = Vec::new();
        while let Some(event) = self.next_system_event() {
            events.extend(event);
        }
        let controllers = self.adapter.events().into_iter();
        events.extend(controllers.map(|(place, event)| (PadId::Adapter(place), event)));
        let presses = events
            .into_iter()
            .filter_map(|(id, event)| self.follow(id, event, bindings));
        presses.collect()
    }

    /// Takes the next event of the system, which can be of no use here, or nothing when there is none left.
    fn next_system_event(&mut self) -> Option<Option<(PadId, PadEvent)>> {
        let system = self.system.as_mut()?;
        let event = system
            .next_event()
            .filter_ev(&axis_dpad_to_button, system)
            .filter_ev(&Jitter::new(), system)?;
        system.update(&event);
        let useful = match event.event {
            EventType::Connected => Some(PadEvent::Connected),
            EventType::Disconnected => Some(PadEvent::Disconnected),
            EventType::ButtonChanged(button, position, code) => Some(PadEvent::Moved {
                button,
                position,
                code: Some(code),
            }),
            _ => None,
        };
        Some(useful.map(|useful| (PadId::System(event.id), useful)))
    }

    /// Follows what happens to a gamepad, and gives the button that has just been pressed.
    fn follow(&mut self, id: PadId, event: PadEvent, bindings: &GamepadBindings) -> Option<KeyPress> {
        match event {
            PadEvent::Connected => self.connect(id, bindings),
            PadEvent::Disconnected => {
                self.ports.disconnect(id);
                self.pads.remove(&id);
                info!("gamepad disconnected");
            }
            PadEvent::Moved {
                button,
                position,
                code,
            } => {
                let pad = self.pads.get_mut(&id)?;
                if !pad.follow(bindings.trigger, button, position) {
                    return None;
                }
                debug!(?button, code = code.map(display), "gamepad button pressed");
                if button != Button::Unknown {
                    return Some(KeyPress {
                        device: BindingDevice::Gamepad(pad.family.clone()),
                        key: BoundKey::Button(button),
                    });
                }
            }
        }
        None
    }

    /// Gives a gamepad to a player, once its layout is known.
    fn connect(&mut self, id: PadId, bindings: &GamepadBindings) {
        let pad = match id {
            PadId::System(id) => self.system_pad(id, bindings),
            PadId::Adapter(place) => {
                let family = &bindings.original_family;
                info!(name = "GameCube adapter", place, family, "gamepad connected");
                Some(Pad::new(family.clone(), None))
            }
        };
        if let Some(pad) = pad {
            self.pads.insert(id, pad);
            self.ports.connect(id);
        }
    }

    /// A gamepad the system offers, once its layout is known.
    fn system_pad(&mut self, id: GamepadId, bindings: &GamepadBindings) -> Option<Pad> {
        let system = self.system.as_mut()?;
        let gamepad = system.gamepad(id);
        let family = bindings.family(gamepad.vendor_id(), gamepad.product_id());
        info!(
            name = gamepad.os_name(),
            maker = gamepad.vendor_id().map(|number| format!("{number:04x}")),
            model = gamepad.product_id().map(|number| format!("{number:04x}")),
            family,
            layout = ?gamepad.mapping_source(),
            "gamepad connected"
        );
        let motor = gamepad
            .is_ff_supported()
            .then(|| Motor::new(system, id, bindings.vibration));
        let motor = motor.transpose().unwrap_or_else(|error| {
            warn!(%error, "the gamepad cannot vibrate");
            None
        });
        Some(Pad::new(family.to_owned(), motor))
    }

    /// Tells whether what the gamepads do is for this game.
    ///
    /// The system already keeps the gamepads it offers for the window in use.
    pub const fn hear(&mut self, is_heard: bool) {
        self.adapter.hear(is_heard);
    }

    /// Why the adapter of the controllers of the original cannot be used, if it is there.
    pub const fn adapter_trouble(&self) -> Option<AdapterTrouble> {
        self.adapter.trouble()
    }

    /// The player who has the keyboard.
    pub fn keyboard_port(&self) -> usize {
        self.ports.keyboard()
    }

    /// The families of the gamepads that are there, each one once.
    pub fn families(&self) -> Vec<&str> {
        let mut families: Vec<_> = self.pads.values().map(|pad| pad.family.as_str()).collect();
        families.sort_unstable();
        families.dedup();
        families
    }

    /// What each player asks for with a gamepad.
    pub fn states(&self, bindings: &GamepadBindings) -> Vec<(usize, ControlState)> {
        let states = self.pads.iter().filter_map(|(id, pad)| {
            let axes = [bindings.side_axis, bindings.ahead_axis];
            let views = [bindings.turn_axis, bindings.tilt_axis];
            let sticks = Sticks {
                movement: Vec2::from(axes.map(|axis| self.value(*id, axis))),
                view: Vec2::from(views.map(|axis| self.value(*id, axis))),
            };
            Some((self.ports.gamepad(*id)?, pad.state(bindings, sticks)))
        });
        states.collect()
    }

    /// Where an axis of a gamepad is, from -1 to 1.
    fn value(&self, id: PadId, axis: Axis) -> f32 {
        match id {
            PadId::System(id) => {
                let gamepad = self
                    .system
                    .as_ref()
                    .and_then(|system| system.connected_gamepad(id));
                gamepad.map_or(0.0, |gamepad| gamepad.value(axis))
            }
            PadId::Adapter(place) => self.adapter.value(place, axis),
        }
    }

    /// Forgets the buttons that are down until they are pressed again.
    pub fn release(&mut self) {
        self.pads.values_mut().for_each(Pad::release);
    }

    /// Makes the gamepads of the given players vibrate, and stops the others.
    pub fn shake(&mut self, shaken: [bool; PORT_COUNT]) {
        let is_shaken = |id: PadId| {
            let port = self.ports.gamepad(id);
            port.is_some_and(|port| shaken.get(port) == Some(&true))
        };
        self.adapter
            .shake(array::from_fn(|place| is_shaken(PadId::Adapter(place))));
        for (id, pad) in &mut self.pads {
            let is_shaken = is_shaken(*id);
            let outcome = pad.motor.as_mut().map(|motor| motor.turn(is_shaken));
            if let Some(Err(error)) = outcome {
                warn!(%error, "the gamepad does not vibrate any more");
                pad.motor = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::bindings::ControlBindings;

    #[test]
    fn the_gamepads_of_the_system_are_known() {
        let text = include_str!("../../../../../content/controls.toml");
        let bindings: ControlBindings = toml::from_str(text).expect("the bindings of the game");
        let mut gamepads = Gamepads::new(&bindings.gamepad);
        gamepads.update(&bindings.gamepad);
        let mut families = gamepads.families().into_iter();
        assert!(families.all(|family| bindings.gamepad.families.contains_key(family)));
        let states = gamepads.states(&bindings.gamepad);
        assert!(states.iter().all(|(port, _)| *port < PORT_COUNT));
        assert!(states.len() <= gamepads.pads.len());
    }
}
