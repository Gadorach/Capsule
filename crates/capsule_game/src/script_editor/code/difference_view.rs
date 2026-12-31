use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, ScrollArea, Sense, Ui, vec2};
use similar::{ChangeTag, TextDiff};

use super::CodeColours;
use crate::interface::InterfaceTexts;

/// Lines that are told around those that are not the same.
const AROUND: usize = 3;
/// Digits of the numbers of the lines.
const DIGITS: usize = 4;
const BEHIND_ADDED: Color32 = Color32::from_rgb(34, 52, 36);
const BEHIND_REMOVED: Color32 = Color32::from_rgb(60, 34, 34);

/// What a script has that the original one has not, and the other way round.
#[derive(Debug, Clone, Copy)]
pub struct DifferenceView<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The original script.
    pub original: &'a str,
    /// The script.
    pub script: &'a str,
}

/// A line of the two scripts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DifferentLine {
    tag: ChangeTag,
    /// Its number in the script, or in the original one when only this one has it.
    number: usize,
    text: String,
}

impl DifferenceView<'_> {
    /// Draws the lines, and gives the one of the script that the player goes to.
    pub fn show(&self, ui: &mut Ui, size: f32) -> Option<usize> {
        let groups = groups(self.original, self.script);
        if groups.is_empty() {
            ui.centered_and_justified(|ui| ui.weak(self.texts.interface("same_as_original")));
            return None;
        }
        let mut chosen = None;
        let area = ScrollArea::both().auto_shrink(false).id_salt("differences");
        area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (position, group) in groups.iter().enumerate() {
                if position > 0 {
                    ui.separator();
                }
                for line in group {
                    if show_line(ui, line, size) {
                        chosen = Some(line.number);
                    }
                }
            }
        });
        chosen
    }
}

/// The lines that are not the same, with some around, those that are close being together.
fn groups(original: &str, script: &str) -> Vec<Vec<DifferentLine>> {
    let difference = TextDiff::from_lines(original, script);
    let groups = difference.grouped_ops(AROUND).into_iter();
    let lines = groups.map(|group| {
        let changes = group
            .iter()
            .flat_map(|operation| difference.iter_changes(operation));
        let lines = changes.map(|change| DifferentLine {
            tag: change.tag(),
            number: change.new_index().or(change.old_index()).unwrap_or_default(),
            text: change.value().trim_end_matches('\n').to_owned(),
        });
        lines.collect()
    });
    lines.collect()
}

/// Draws a line, and tells whether the player goes to it.
fn show_line(ui: &mut Ui, line: &DifferentLine, size: f32) -> bool {
    let (sign, colour, behind) = match line.tag {
        ChangeTag::Equal => (' ', CodeColours::NUMBER, Color32::TRANSPARENT),
        ChangeTag::Insert => ('+', CodeColours::ADDED, BEHIND_ADDED),
        ChangeTag::Delete => ('-', CodeColours::REMOVED, BEHIND_REMOVED),
    };
    let font = FontId::monospace(size);
    let mut job = LayoutJob::default();
    let number = format!("{:>DIGITS$} {sign} ", line.number + 1);
    job.append(&number, 0.0, TextFormat::simple(font.clone(), colour));
    let text = if line.tag == ChangeTag::Equal {
        ui.visuals().weak_text_color()
    } else {
        ui.visuals().text_color()
    };
    job.append(&line.text, 0.0, TextFormat::simple(font, text));
    let galley = ui.painter().layout_job(job);
    let width = galley
        .size()
        .x
        .max(ui.available_width().min(ui.clip_rect().width()));
    let (rect, response) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::click());
    ui.painter().rect_filled(rect, 0.0, behind);
    ui.painter().galley(rect.min, galley, colour);
    response.clicked() && line.tag != ChangeTag::Delete
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(group: &[DifferentLine], tag: ChangeTag) -> Vec<usize> {
        let tagged = group.iter().filter(|line| line.tag == tag);
        tagged.map(|line| line.number).collect()
    }

    #[test]
    fn the_lines_that_change_come_with_those_around() {
        let original: String = (0..30).map(|line| format!("line {line}\n")).collect();
        let script = original.replace("line 4\n", "other\n").replace("line 25\n", "");
        let groups = groups(&original, &script);
        assert_eq!(groups.len(), 2);
        assert_eq!(numbers(&groups[0], ChangeTag::Equal), [1, 2, 3, 5, 6, 7]);
        assert_eq!(numbers(&groups[0], ChangeTag::Insert), [4]);
        assert_eq!(numbers(&groups[1], ChangeTag::Delete), [25]);
        assert!(groups.iter().flatten().all(|line| !line.text.contains('\n')));
    }
}
