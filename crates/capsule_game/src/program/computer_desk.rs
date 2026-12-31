use capsule_screen::computer::{AskedKey, ComputerOrder, ComputerSheet, ControlKeys, DeviceSheet};
use rhai::serde::to_dynamic;
use tracing::warn;

use crate::input::ControlSheet;
use crate::input::bindings::{BindingChange, BindingDevice, BindingPlace, Control, ControlMoment};
use crate::interface::KeyLabels;
use crate::screen::ScreenView;
use crate::settings::DisplaySettings;

/// Lets a screen know how the computer shows the game and what its keys do, and change them.
#[derive(Debug, Clone, Default)]
pub(super) struct ComputerDesk {
    /// The place that waits for a key, as the screen has asked for it.
    awaited: Option<AskedKey>,
}

impl ComputerDesk {
    /// Whether the next key is for the screen, whatever it does elsewhere.
    pub(super) const fn is_waiting(&self) -> bool {
        self.awaited.is_some()
    }

    /// Does what the screen of the player asks, `samples` being the numbers the graphics card has, and tells it what is known.
    /// Gives what changes of the keys.
    pub(super) fn follow(
        &mut self,
        screen: Option<&ScreenView>,
        labels: &KeyLabels,
        samples: &[u32],
        display: &mut DisplaySettings,
    ) -> Option<BindingChange> {
        let Some(screen) = screen.filter(|screen| screen.watches_computer()) else {
            self.awaited = None;
            return None;
        };
        let sheet = &labels.sheet;
        let mut change = self.receive(sheet);
        for order in screen.take_computer_orders() {
            match order {
                ComputerOrder::Show(shown) => display.show(shown, samples),
                ComputerOrder::AwaitKey(asked) => {
                    self.awaited = Some(asked).filter(|asked| place_of(sheet, asked).is_some());
                }
                ComputerOrder::KeepKeys => self.awaited = None,
                ComputerOrder::RemoveKey(asked) => {
                    let place = place_of(sheet, &asked).filter(|place| place.key.is_some());
                    change = place.map(|place| BindingChange::Bind { place, key: None });
                }
                ComputerOrder::ResetKeys(device) => {
                    change = device_of(sheet, &device).cloned().map(BindingChange::Reset);
                }
            }
        }
        match to_dynamic(self.sheet(labels, samples, display)) {
            Ok(known) => screen.tell_computer(known),
            Err(error) => warn!("the screen does not know the computer: {error}"),
        }
        change
    }

    /// Gives the key that has been pressed to the place that waited for it.
    fn receive(&mut self, sheet: &ControlSheet) -> Option<BindingChange> {
        let press = sheet.press?;
        let place = place_of(sheet, self.awaited.as_ref()?)?;
        if place.is_kept_by(press.key) {
            self.awaited = None;
            return None;
        }
        if press.device != place.device {
            return None;
        }
        self.awaited = None;
        Some(BindingChange::Bind {
            place,
            key: Some(press.key),
        })
    }

    fn sheet(&self, labels: &KeyLabels, samples: &[u32], display: &DisplaySettings) -> ComputerSheet {
        let device = |device: &BindingDevice| DeviceSheet {
            id: device.id().to_owned(),
            name: labels.device(device).to_owned(),
            is_used: device == labels.sheet.device,
            controls: ControlMoment::ALL
                .into_iter()
                .flat_map(|moment| {
                    let controls = moment.controls().into_iter();
                    controls.map(move |control| (moment, control))
                })
                .map(|(moment, control)| ControlKeys {
                    id: control.name(),
                    name: labels.texts.control(control.name()).to_owned(),
                    moment: moment.name(),
                    keys: {
                        let keys = labels.sheet.bindings.keys(device, control).into_iter();
                        keys.map(|key| labels.key(device, key)).collect()
                    },
                })
                .collect(),
        };
        ComputerSheet {
            shown: display.shown(),
            resolutions: DisplaySettings::RESOLUTIONS.to_vec(),
            samples: samples.to_vec(),
            devices: labels.sheet.devices.iter().map(device).collect(),
            awaited: self.awaited.clone(),
        }
    }
}

fn device_of<'a>(sheet: &ControlSheet<'a>, id: &str) -> Option<&'a BindingDevice> {
    sheet.devices.iter().find(|device| device.id() == id)
}

/// The place a screen names, unless its device is not there any more.
fn place_of(sheet: &ControlSheet, asked: &AskedKey) -> Option<BindingPlace> {
    let device = device_of(sheet, &asked.device)?;
    let control = Control::named(&asked.control)?;
    Some(BindingPlace {
        key: sheet.bindings.keys(device, control).get(asked.place).copied(),
        device: device.clone(),
        control,
    })
}
