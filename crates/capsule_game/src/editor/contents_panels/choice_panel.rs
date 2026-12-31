use capsule_content::definition::contents::{ScreenContents, ScreenGoal};
use egui::{DragValue, Ui};

use super::ContentsTools;
use crate::editor::new_pieces::new_choice;

/// How much the rank of a choice changes by for each point of the mouse.
const ORDER_SPEED: f32 = 0.05;
/// How much the turn of a choice changes by for each point of the mouse, in degrees.
const TURN_SPEED: f32 = 0.05;

impl ContentsTools<'_> {
    /// Lets the player make a choice of a piece, and tell where it leads.
    pub(super) fn show_choice(&self, ui: &mut Ui, piece: &str, contents: &mut ScreenContents) {
        let known = contents.choices.iter().find(|(_, choice)| choice.piece == piece);
        let name = known.map(|(name, _)| name.clone());
        let mut is_choice = name.is_some();
        self.line(ui, "choice", |ui| ui.checkbox(&mut is_choice, ""));
        match name {
            None if is_choice => {
                let choice = new_choice(contents, piece, ScreenGoal::Close);
                contents.choices.insert(piece.to_owned(), choice);
            }
            Some(name) if !is_choice => {
                contents.choices.remove(&name);
            }
            Some(name) => {
                let none = (None, self.texts.interface("none").to_owned());
                let others = contents.pieces.keys().filter(|other| *other != piece);
                let others = others.map(|other| (Some(other.clone()), other.clone()));
                let others: Vec<_> = std::iter::once(none).chain(others).collect();
                if let Some(choice) = contents.choices.get_mut(&name) {
                    self.show_goal(ui, "choice goal", &mut choice.goal);
                    self.line(ui, "turn_among", |ui| {
                        ui.add(DragValue::new(&mut choice.order).speed(ORDER_SPEED))
                    });
                    self.line(ui, "choice_ring", |ui| {
                        self.choose(ui, "choice ring", &others, &mut choice.ring)
                    });
                    self.line(ui, "choice_label", |ui| {
                        self.choose(ui, "choice label", &others, &mut choice.label)
                    });
                    let turns = [
                        ("choice_turn", &mut choice.turn),
                        ("choice_ring_turn", &mut choice.ring_turn),
                    ];
                    for (title, turn) in turns {
                        self.line(ui, title, |ui| ui.add(DragValue::new(turn).speed(TURN_SPEED)));
                    }
                }
            }
            None => {}
        }
    }
}
