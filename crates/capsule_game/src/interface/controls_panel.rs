use egui::{Button, Grid, Response, ScrollArea, Ui};

use super::KeyLabels;
use crate::input::AdapterTrouble;
use crate::input::bindings::{BindingChange, BindingDevice, BindingPlace, BoundKey, Control, ControlMoment};

const HEIGHT: f32 = 380.0;
const COLUMNS: usize = 3;
const WAITING: &str = "\u{2026}";
const ADD: &str = "+";
const REMOVE: &str = "\u{d7}";

/// The keys, which the player can change.
#[derive(Debug, Clone, Default)]
pub struct ControlsPanel {
    /// The device whose keys are shown, or nothing for the one used last.
    shown: Option<BindingDevice>,
    /// The place that waits for a key.
    waiting: Option<BindingPlace>,
    /// Whether a button of the mouse that has just been chosen may still be down.
    is_settling: bool,
}

/// What is drawn for the place that waits for a key.
struct WaitingCell {
    cell: Response,
    remove: Option<Response>,
}

impl ControlsPanel {
    /// Whether the next key is for the panel.
    pub const fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Draws the keys, and gives what the player changes.
    pub fn show(&mut self, ui: &mut Ui, labels: &KeyLabels) -> Option<BindingChange> {
        let waiting = self.waiting.clone();
        let device = self.choose_device(ui, labels);
        let mut cell = None;
        let mut change = None;
        ScrollArea::vertical().max_height(HEIGHT).show(ui, |ui| {
            for moment in ControlMoment::ALL {
                ui.strong(labels.texts.interface(moment.name()));
                Grid::new(moment.name())
                    .num_columns(COLUMNS)
                    .striped(true)
                    .show(ui, |ui| {
                        for control in moment.controls() {
                            ui.label(labels.texts.control(control.name()));
                            let original = labels.sheet.bindings.original_button(control);
                            ui.weak(original.unwrap_or_default());
                            let keys = ui.horizontal(|ui| self.show_keys(ui, labels, &device, control));
                            cell = keys.inner.or(cell.take());
                            ui.end_row();
                        }
                    });
            }
        });
        if ui.button(labels.texts.interface("usual_keys")).clicked() {
            change = Some(BindingChange::Reset(device));
        }
        if let Some((place, cell)) = waiting.zip(cell) {
            change = self.follow(place, &cell, labels).or(change);
        }
        let is_busy = ui.input(|input| input.pointer.any_down() || input.pointer.any_released());
        self.is_settling &= is_busy;
        change
    }

    /// Draws the choice of the device, which follows the gamepad in use.
    fn choose_device(&mut self, ui: &mut Ui, labels: &KeyLabels) -> BindingDevice {
        let sheet = &labels.sheet;
        let used = sheet.press.map(|press| &press.device);
        if let Some(used @ BindingDevice::Gamepad(_)) = used.filter(|_| self.waiting.is_none()) {
            self.shown = Some(used.clone());
        }
        let shown = self.shown.take().filter(|device| sheet.devices.contains(device));
        let mut shown = shown.unwrap_or_else(|| sheet.device.clone());
        ui.horizontal(|ui| {
            for device in sheet.devices {
                let choice = ui.selectable_value(&mut shown, device.clone(), labels.device(device));
                if choice.clicked() {
                    self.waiting = None;
                }
            }
        });
        if let Some(trouble) = sheet.adapter_trouble {
            let text = match trouble {
                AdapterTrouble::WithoutDriver => "adapter_driver",
                AdapterTrouble::Unavailable => "adapter_unavailable",
            };
            ui.weak(labels.texts.interface(text));
        }
        self.shown = Some(shown.clone());
        shown
    }

    /// Draws the keys of a control.
    fn show_keys(
        &mut self,
        ui: &mut Ui,
        labels: &KeyLabels,
        device: &BindingDevice,
        control: Control,
    ) -> Option<WaitingCell> {
        let keys = labels.sheet.bindings.keys(device, control);
        let mut waiting = None;
        for key in keys.into_iter().map(Some).chain([None]) {
            let place = BindingPlace {
                device: device.clone(),
                control,
                key,
            };
            if self.waiting.as_ref() == Some(&place) {
                waiting = Some(WaitingCell {
                    cell: ui.add(Button::selectable(true, WAITING)),
                    remove: key.map(|_| ui.button(REMOVE)),
                });
                continue;
            }
            let name = key.map_or_else(|| ADD.to_owned(), |key| labels.key(device, key));
            let cell = ui.button(name);
            if cell.gained_focus() {
                cell.scroll_to_me(None);
            }
            if cell.clicked() && !self.is_settling {
                self.waiting = Some(place);
            }
        }
        waiting
    }

    /// Gives the key that has been pressed to the place that waited for it.
    fn follow(
        &mut self,
        place: BindingPlace,
        WaitingCell { cell, remove }: &WaitingCell,
        labels: &KeyLabels,
    ) -> Option<BindingChange> {
        if remove.as_ref().is_some_and(Response::clicked) {
            self.waiting = None;
            return Some(BindingChange::Bind { place, key: None });
        }
        let press = labels.sheet.press?;
        let is_over = |response: &Response| response.contains_pointer();
        match press.key {
            BoundKey::Mouse(_) if remove.as_ref().is_some_and(is_over) => return None,
            BoundKey::Mouse(_) if !is_over(cell) => {
                self.waiting = None;
                return None;
            }
            BoundKey::Mouse(_) => self.is_settling = true,
            key if place.is_kept_by(key) => {
                self.waiting = None;
                return None;
            }
            _ => {}
        }
        if press.device != place.device {
            return None;
        }
        self.waiting = None;
        Some(BindingChange::Bind {
            place,
            key: Some(press.key),
        })
    }
}
