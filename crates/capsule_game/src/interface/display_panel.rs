use egui::{ComboBox, Grid, Ui};

use super::InterfaceTexts;
use crate::settings::DisplaySettings;

/// The choices of how the game is shown.
#[derive(Debug, Clone, Copy)]
pub struct DisplayPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Numbers of samples per pixel the graphics card has.
    pub samples: &'a [u32],
}

impl DisplayPanel<'_> {
    /// Draws the choices, which change the settings at once.
    pub fn show(&self, ui: &mut Ui, display: &mut DisplaySettings) {
        let text = |name| self.texts.interface(name);
        Grid::new("display").num_columns(2).show(ui, |ui| {
            ui.label(text("full_screen"));
            ui.checkbox(&mut display.full_screen, "");
            ui.end_row();

            ui.label(text("fills_window"));
            ui.checkbox(&mut display.fills_window, "");
            ui.end_row();

            ui.label(text("frame_rate"));
            let rates = [(true, "display_rate"), (false, "unlimited")];
            choose(ui, "frame_rate", &mut display.vertical_sync, &rates, |name| {
                text(name).to_owned()
            });
            ui.end_row();

            ui.label(text("resolution"));
            let resolutions = DisplaySettings::RESOLUTIONS.map(|share| (share, share));
            choose(ui, "resolution", &mut display.resolution, &resolutions, |share| {
                format!("{share} %")
            });
            ui.end_row();

            ui.label(text("smoothing"));
            let samples: Vec<_> = self.samples.iter().map(|count| (*count, *count)).collect();
            choose(ui, "smoothing", &mut display.samples, &samples, |count| {
                if count == 1 {
                    text("none").to_owned()
                } else {
                    format!("{count}x")
                }
            });
            ui.end_row();

            ui.label(text("picture_count"));
            ui.checkbox(&mut display.counts_pictures, "");
            ui.end_row();
        });
    }
}

/// Draws a list of values, each one with what `name` makes its name of.
fn choose<Value: Copy + PartialEq, Key: Copy>(
    ui: &mut Ui,
    id: &str,
    chosen: &mut Value,
    values: &[(Value, Key)],
    name: impl Fn(Key) -> String,
) {
    let current = values.iter().find(|(value, _)| value == chosen);
    ComboBox::from_id_salt(id)
        .selected_text(current.map_or_else(String::new, |(_, key)| name(*key)))
        .show_ui(ui, |ui| {
            for (value, key) in values {
                ui.selectable_value(chosen, *value, name(*key));
            }
        });
}
