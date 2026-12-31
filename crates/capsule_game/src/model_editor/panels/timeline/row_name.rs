use capsule_modelling::movement::KeyOwner;
use capsule_modelling::outline::OutlineNode;
use egui::{Color32, FontId, Rect, Ui, pos2};

use super::key_row::KeyRow;
use super::sheet_colours::{AXES, NUMBER, UNPLAYED};
use crate::model_editor::panels::NodeLabels;
use crate::model_editor::work::property_name;

const NAME_SIZE: f32 = 12.0;
const HINT_SIZE: f32 = 11.0;
/// Space before the name of a line, for each step it is under the first one.
const NAME_STEP: f32 = 12.0;
/// Least space between the name and what is said of it.
const HINT_SPACE: f32 = 6.0;
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];
/// How much brighter the name of a line is under the mouse.
const HOVERED: f32 = 1.4;

/// What is written before a line of the keys.
#[derive(Debug, Clone, Copy)]
pub(super) struct RowName<'a> {
    /// The names of what the model is made of.
    pub(super) labels: NodeLabels<'a>,
    /// The part whose joints move.
    pub(super) part: usize,
    /// The line.
    pub(super) row: KeyRow,
    /// Whether the game follows its keys.
    pub(super) is_played: bool,
    /// Whether the mouse is over it.
    pub(super) is_hovered: bool,
}

impl RowName<'_> {
    /// Writes it, and that the line does nothing if there is room for it.
    pub(super) fn draw(&self, ui: &Ui, rect: Rect) {
        let (depth, name, colour) = self.name();
        let colour = if self.is_hovered {
            colour.gamma_multiply(HOVERED)
        } else {
            colour
        };
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        let name = painter.layout_no_wrap(name, FontId::proportional(NAME_SIZE), colour);
        let start = rect.left() + depth * NAME_STEP;
        let end = start + name.size().x;
        let place = |height: f32, left: f32| pos2(left, rect.center().y - height / 2.0);
        painter.galley(place(name.size().y, start), name, colour);
        if !self.is_played {
            let hint = self.labels.texts.interface("no_effect").to_owned();
            let hint = painter.layout_no_wrap(hint, FontId::proportional(HINT_SIZE), UNPLAYED);
            let left = rect.right() - HINT_SPACE - hint.size().x;
            if left >= end + HINT_SPACE {
                painter.galley(place(hint.size().y, left), hint, UNPLAYED);
            }
        }
    }

    /// How far it is from the left, in steps, then what it says and its colour.
    fn name(&self) -> (f32, String, Color32) {
        let texts = self.labels.texts;
        let part = self.part;
        let (depth, name, colour) = match self.row {
            KeyRow::All => (0.0, texts.interface("all").to_owned(), NUMBER),
            KeyRow::Owner(KeyOwner::Joint(joint)) => {
                (1.0, self.labels.node(OutlineNode::Joint { part, joint }), NUMBER)
            }
            KeyRow::Owner(KeyOwner::Material(material)) => {
                let node = OutlineNode::Material { surface: 0, material };
                (1.0, self.labels.node(node), NUMBER)
            }
            KeyRow::Property(property) => (2.0, property_name(texts, property), NUMBER),
            KeyRow::Number(track) => {
                let title = property_name(texts, track.property);
                let axis = AXIS_NAMES.get(track.axis).copied().unwrap_or_default();
                let colour = AXES.get(track.axis).copied().unwrap_or(NUMBER);
                (2.0, format!("{title} {axis}"), colour)
            }
        };
        (depth, name, if self.is_played { colour } else { UNPLAYED })
    }
}
