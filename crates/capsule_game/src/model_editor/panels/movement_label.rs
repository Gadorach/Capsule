use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontSelection, Style};

/// How a movement is called.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MovementLabel {
    /// What it is.
    pub title: String,
    /// How the files call it, when that says more.
    pub detail: String,
}

impl MovementLabel {
    /// Whether some words, in small letters, are in it.
    pub fn has(&self, wanted: &str) -> bool {
        self.title.to_lowercase().contains(wanted) || self.detail.to_lowercase().contains(wanted)
    }

    /// The text to show, what the files say being less seen.
    pub fn text(&self, style: &Style) -> LayoutJob {
        let font = FontSelection::Default.resolve(style);
        let format = |color| TextFormat::simple(font.clone(), color);
        // The title takes the colour of the button it is on.
        let mut text = LayoutJob::single_section(self.title.clone(), format(Color32::PLACEHOLDER));
        if !self.detail.is_empty() {
            let space = font.size / 2.0;
            text.append(&self.detail, space, format(style.visuals.weak_text_color()));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movement_is_found_by_what_it_is_or_by_its_name_in_the_files() {
        let label = MovementLabel {
            title: "Dash gauche".to_owned(),
            detail: "dash_side 1:4".to_owned(),
        };
        assert!(label.has("gauche") && label.has("dash_side") && label.has("1:4"));
        assert!(!label.has("droite"));
        assert_eq!(label.text(&Style::default()).text, "Dash gauchedash_side 1:4");
    }
}
