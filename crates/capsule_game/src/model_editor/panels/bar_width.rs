use egui::{Color32, TextStyle, Ui};

use crate::panel_look::BUTTON_WIDTH;

/// Space that a line between the groups of a bar takes.
const SEPARATOR_WIDTH: f32 = 6.0;

/// Measures what is to be in a bar, so that it is shorter when the window is narrow.
#[derive(Debug, Clone, Copy)]
pub(super) struct BarWidth {
    /// Space it takes.
    pub(super) total: f32,
    spacing: f32,
}

impl BarWidth {
    /// Nothing yet.
    pub(super) fn new(ui: &Ui) -> Self {
        Self {
            total: 0.0,
            spacing: ui.spacing().item_spacing.x,
        }
    }

    /// Adds something of a width.
    pub(super) fn with(self, width: f32) -> Self {
        Self {
            total: self.total + width + self.spacing,
            ..self
        }
    }

    /// Adds buttons that have an icon.
    pub(super) fn with_icons(self, count: u8) -> Self {
        (0..count).fold(self, |width, _| width.with(BUTTON_WIDTH))
    }

    /// Adds lines between groups.
    pub(super) fn with_separators(self, count: u8) -> Self {
        (0..count).fold(self, |width, _| width.with(SEPARATOR_WIDTH))
    }

    /// Adds buttons that have a title.
    pub(super) fn with_titles<'a>(self, ui: &Ui, titles: impl IntoIterator<Item = &'a str>) -> Self {
        let font = TextStyle::Button.resolve(ui.style());
        let around = ui.spacing().button_padding.x * 2.0;
        titles.into_iter().fold(self, |width, title| {
            let title = ui
                .painter()
                .layout_no_wrap(title.to_owned(), font.clone(), Color32::WHITE);
            width.with(title.size().x + around)
        })
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, RawInput};

    use super::*;
    use crate::panel_look::Icon;

    #[test]
    fn a_bar_is_as_wide_as_what_is_measured() {
        let context = Context::default();
        let mut output = context.run_ui(RawInput::default(), |ui| {
            let measured = BarWidth::new(ui)
                .with_titles(ui, ["Save", "Close"])
                .with_separators(1)
                .with_icons(1);
            let row = ui.horizontal(|ui| {
                let _ = ui.button("Save");
                let _ = ui.selectable_label(true, "Close");
                ui.separator();
                Icon::Open.button(ui);
            });
            let width = row.response.rect.width() + ui.spacing().item_spacing.x;
            assert!((width - measured.total).abs() < 1.0, "{width} {}", measured.total);
        });
        // Nothing is drawn.
        output.textures_delta.clear();
    }
}
