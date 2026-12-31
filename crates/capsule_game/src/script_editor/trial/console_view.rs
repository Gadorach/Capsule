use std::collections::VecDeque;

use capsule_screen::player::PrintedLine;
use egui::{Grid, ScrollArea, Ui};

use crate::interface::InterfaceTexts;

/// The number of the line and what it has written.
const COLUMNS: usize = 2;

/// Shows what the scripts have written.
#[derive(Debug, Clone, Copy)]
pub struct ConsoleView<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The lines.
    pub lines: &'a VecDeque<PrintedLine>,
}

impl ConsoleView<'_> {
    /// Draws the lines, the last one being seen until the player goes up.
    pub fn show(&self, ui: &mut Ui) {
        let Self { texts, lines } = *self;
        if lines.is_empty() {
            ui.weak(texts.interface("nothing"));
            return;
        }
        let height = ui.text_style_height(&egui::TextStyle::Monospace);
        // The rows of a grid are at least this tall.
        ui.spacing_mut().interact_size.y = height;
        let area = ScrollArea::both()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .id_salt("console");
        area.show_rows(ui, height, lines.len(), |ui, rows| {
            Grid::new("console lines")
                .num_columns(COLUMNS)
                .start_row(rows.start)
                .show(ui, |ui| {
                    for line in lines.range(rows) {
                        let number = line.line.map_or_else(String::new, |line| (line + 1).to_string());
                        ui.weak(number);
                        ui.monospace(&line.text);
                        ui.end_row();
                    }
                });
        });
    }
}
