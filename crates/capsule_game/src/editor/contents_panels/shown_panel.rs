use capsule_content::definition::common::LocalisedText;
use capsule_content::definition::contents::{AddedPiece, ShownThing};
use capsule_content::library::ContentLibrary;
use egui::{DragValue, TextEdit, Ui};

use super::ContentsTools;
use super::contents_tools::LIST_BUTTON_WIDTH;
use crate::editor::PictureShelf;
use crate::editor::pieces::file_label;

/// How much a position changes by for each point of the mouse.
const POSITION_SPEED: f32 = 0.05;

impl ContentsTools<'_> {
    /// Lets the player change what a piece shows and how it moves, and tells whether it shows something else, which can
    /// have any size.
    pub(super) fn show_shown(
        &self,
        ui: &mut Ui,
        piece: &mut AddedPiece,
        library: &ContentLibrary,
        shelf: &mut PictureShelf,
    ) -> bool {
        match &mut piece.shows {
            ShownThing::Piece(shown) => {
                let mut files = self.things.files.clone();
                if !files.iter().any(|(file, _)| *file == shown.scene) {
                    files.insert(0, (shown.scene.clone(), file_label(&shown.scene)));
                }
                let before = shown.clone();
                let is_other = self.line(ui, "file", |ui| {
                    self.choose(ui, "shown file", &files, &mut shown.scene)
                });
                if is_other {
                    (shown.piece, piece.movement) = (0, None);
                }
                let Some(scene) = shelf.scene(&shown.scene) else {
                    return is_other;
                };
                let last = scene.pieces.len().saturating_sub(1);
                self.line(ui, "object", |ui| {
                    let position = DragValue::new(&mut shown.piece).speed(POSITION_SPEED);
                    ui.add(position.range(0..=last).suffix(format!(" / {last}")));
                });
                let movements = scene
                    .pieces
                    .get(shown.piece)
                    .map_or(0, |piece| piece.animations.len());
                if movements > 0 {
                    let none = (None, self.texts.interface("none").to_owned());
                    let movements = (0..movements).map(|movement| (Some(movement), movement.to_string()));
                    let movements: Vec<_> = std::iter::once(none).chain(movements).collect();
                    self.line(ui, "movement", |ui| {
                        self.choose(ui, "shown movement", &movements, &mut piece.movement)
                    });
                }
                *shown != before
            }
            ShownThing::Picture(file) => {
                self.line(ui, "picture", |ui| ui.weak(file_label(file)));
                false
            }
            ShownThing::Text { style, words } => {
                self.line(ui, "style", |ui| {
                    self.choose(ui, "text style", &self.things.styles, style)
                });
                self.show_words(ui, words);
                false
            }
            ShownThing::Ring(ring) => {
                self.line(ui, "style", |ui| {
                    self.choose(ui, "ring style", &self.things.styles, &mut ring.style)
                });
                self.show_words(ui, &mut ring.words);
                for (title, length) in [("radius", &mut ring.radius), ("gap", &mut ring.gap)] {
                    self.line(ui, title, |ui| ui.add(DragValue::new(length)));
                }
                for (title, colours) in [("outside", &mut ring.outside), ("inside", &mut ring.inside)] {
                    self.line(ui, title, |ui| {
                        for colour in colours {
                            ui.color_edit_button_srgb(colour);
                        }
                    });
                }
                false
            }
            ShownThing::Borg {
                borg,
                colour,
                movement,
                ..
            } => {
                self.line(ui, "borg", |ui| {
                    self.choose(ui, "shown borg", &self.things.borgs, borg)
                });
                let Some(known) = library.borgs.get(borg) else {
                    return false;
                };
                if !known.appearances.contains_key(colour) {
                    colour.clone_from(&known.default_colour);
                }
                let colours = known.appearances.keys();
                let colours = colours.map(|colour| (colour.clone(), self.texts.colour(colour).to_owned()));
                self.line(ui, "colour", |ui| {
                    self.choose(ui, "borg colour", &colours.collect::<Vec<_>>(), colour)
                });
                let label = |name: &String| self.texts.movement(name).unwrap_or_else(|| name.clone());
                let movements = known.clips.keys().chain(known.sequences.keys());
                let mut movements: Vec<_> = movements.map(|name| (name.clone(), label(name))).collect();
                movements.sort();
                movements.dedup();
                if let Some((first, _)) = movements.first()
                    && !movements.iter().any(|(name, _)| name == movement)
                {
                    movement.clone_from(first);
                }
                self.line(ui, "movement", |ui| {
                    self.choose(ui, "borg movement", &movements, movement)
                });
                false
            }
        }
    }

    /// Lets the player write something in each language.
    fn show_words(&self, ui: &mut Ui, words: &mut LocalisedText) {
        for language in &self.things.languages {
            ui.label(language);
            let mut written = words.0.get(language).cloned().unwrap_or_default();
            let field = TextEdit::singleline(&mut written).id_salt(("words", language));
            if ui.add(field.desired_width(LIST_BUTTON_WIDTH)).changed() {
                if written.is_empty() {
                    words.0.remove(language);
                } else {
                    words.0.insert(language.clone(), written);
                }
            }
            ui.end_row();
        }
    }
}
