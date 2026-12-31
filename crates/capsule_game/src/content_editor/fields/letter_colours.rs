use capsule_content::definition::PaletteDefinition;
use capsule_model::text::MarkedText;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Grid, Sense, Ui, vec2};

use crate::interface::InterfaceTexts;

/// Least light of the letters on the dark fields of the editor, from 0 to 1.
const LEAST_LIGHT: f32 = 0.55;
const SWATCH: f32 = 18.0;
/// Width of the outline of the letters around their colour.
const OUTLINE: f32 = 3.0;
const CORNER: f32 = 3.0;
/// Room between two colours.
const GAP: f32 = 4.0;
const SWATCHES_ACROSS: usize = 8;

/// The colours that the letters of a text of the game can have.
#[derive(Debug, Clone, Copy)]
pub struct LetterColours<'a>(pub &'a PaletteDefinition);

impl LetterColours<'_> {
    /// Lays out a text, those of its letters that have no colour of their own having the usual one.
    pub fn job(self, text: &MarkedText, font: &FontId, usual: Color32) -> LayoutJob {
        let mut job = LayoutJob {
            keep_trailing_whitespace: true,
            ..LayoutJob::default()
        };
        for (part, colour) in text.parts() {
            let own = colour.and_then(|colour| self.0.colours.get(colour));
            let colour = own.map_or(usual, |own| readable(shown(own.inside)));
            job.append(&text.plain()[part], 0.0, TextFormat::simple(font.clone(), colour));
        }
        if job.sections.is_empty() {
            job.append("", 0.0, TextFormat::simple(font.clone(), usual));
        }
        job
    }

    /// Draws all the colours, and gives the one that the player takes, or nothing for the usual one of the text.
    pub fn show(self, ui: &mut Ui, texts: &InterfaceTexts) -> Option<Option<usize>> {
        let mut taken = None;
        if ui.button(texts.interface("usual_colour")).clicked() {
            taken = Some(None);
        }
        let grid = Grid::new("letter colours")
            .min_col_width(SWATCH)
            .spacing([GAP; 2]);
        grid.show(ui, |ui| {
            for (index, colour) in self.0.colours.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(SWATCH, SWATCH), Sense::click());
                let painter = ui.painter();
                painter.rect_filled(rect, CORNER, shown(colour.outline));
                painter.rect_filled(rect.shrink(OUTLINE), CORNER, shown(colour.inside));
                if response.on_hover_text(index.to_string()).clicked() {
                    taken = Some(Some(index));
                }
                if (index + 1) % SWATCHES_ACROSS == 0 {
                    ui.end_row();
                }
            }
        });
        if taken.is_some() {
            ui.close();
        }
        taken
    }
}

fn shown(colour: [f32; 3]) -> Color32 {
    let [red, green, blue] = colour.map(|part| (part * f32::from(u8::MAX)).round() as u8);
    Color32::from_rgb(red, green, blue)
}

/// The colour itself, or a lighter one when it would be too dark to be read.
fn readable(colour: Color32) -> Color32 {
    let light = colour.intensity();
    if light >= LEAST_LIGHT {
        return colour;
    }
    colour.lerp_to_gamma(Color32::WHITE, (LEAST_LIGHT - light) / (1.0 - light))
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::LetterColour;

    use super::*;

    #[test]
    fn each_part_of_a_text_has_its_colour() {
        let blue = LetterColour {
            inside: [0.0, 0.0, 1.0],
            outline: [1.0; 3],
        };
        let palette = PaletteDefinition { colours: vec![blue] };
        let text = MarkedText::read("I am {colour 0}Red{colour}{colour 7}!");
        let usual = Color32::from_rgb(200, 200, 200);
        let job = LetterColours(&palette).job(&text, &FontId::default(), usual);
        assert_eq!(job.text, "I am Red!");
        let colours: Vec<_> = job.sections.iter().map(|section| section.format.color).collect();
        // A colour that the palette does not have is the usual one.
        assert_eq!(colours, [usual, readable(Color32::BLUE), usual]);
    }

    #[test]
    fn a_dark_colour_is_made_lighter() {
        for dark in [Color32::BLACK, Color32::BLUE, Color32::from_rgb(22, 102, 151)] {
            let light = readable(dark);
            assert!((light.intensity() - LEAST_LIGHT).abs() < 0.01, "{light:?}");
        }
        assert_eq!(readable(Color32::YELLOW), Color32::YELLOW);
    }
}
