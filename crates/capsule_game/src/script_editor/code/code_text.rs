use std::sync::Arc;

use capsule_script::source::{Word, words};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{FontId, Galley, Ui};

use super::CodeColours;

/// The coloured text of a script, made again when it changes.
#[derive(Debug, Clone, Default)]
pub struct CodeText {
    job: LayoutJob,
    font: FontId,
}

impl CodeText {
    /// Lays a text out.
    pub fn galley(&mut self, ui: &Ui, text: &str, font: &FontId) -> Arc<Galley> {
        if self.job.text != text || self.font != *font || self.job.sections.is_empty() {
            self.font = font.clone();
            self.job = job(text, &words(text), font);
        }
        ui.fonts_mut(|fonts| fonts.layout_job(self.job.clone()))
    }
}

/// The text with the colour of each word, the blanks going with the word before.
fn job(text: &str, words: &[Word], font: &FontId) -> LayoutJob {
    let mut job = LayoutJob {
        wrap: TextWrapping::no_max_width(),
        keep_trailing_whitespace: true,
        ..LayoutJob::default()
    };
    let mut start = 0;
    let mut colour = CodeColours::word_or_plain(text, words, 0);
    for index in 1..words.len() {
        let next = CodeColours::word(text, words, index);
        if next != colour {
            let end = words[index].start;
            job.append(&text[start..end], 0.0, TextFormat::simple(font.clone(), colour));
            (start, colour) = (end, next);
        }
    }
    job.append(&text[start..], 0.0, TextFormat::simple(font.clone(), colour));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_text_is_laid_out_in_its_order() {
        for text in [
            "",
            "  ",
            "fn start(screen) {\n    // Été\n    screen.values.a = \"b\";\n}\n",
        ] {
            let job = job(text, &words(text), &FontId::default());
            assert_eq!(job.text, text);
            let sections = job.sections.iter().map(|section| section.byte_range.clone());
            let mut last = 0;
            for range in sections {
                assert_eq!(range.start.0, last);
                last = range.end.0;
            }
            assert_eq!(last, text.len());
        }
    }
}
