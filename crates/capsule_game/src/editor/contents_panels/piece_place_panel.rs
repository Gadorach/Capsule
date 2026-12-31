use capsule_content::definition::contents::{AddedPiece, LayerPlace, ScreenContents};
use capsule_model::scene::Filling;
use egui::{DragValue, Grid, Ui};

use super::{ContentsTools, PieceSurroundings};
use crate::editor::pieces::{can_follow, follow, layer_label};
use crate::screen::{ScreenPiece, SpaceScreen};

/// How much a rank changes by for each point of the mouse.
const RANK_SPEED: f32 = 0.05;
/// How much a share of the way to a side changes by for each point of the mouse.
const HOLD_SPEED: f32 = 0.01;
/// Names of the axes across and upwards, before their values.
const AXES: [&str; 2] = ["X ", "Y "];
/// How something takes the room of the picture, with the text of each way.
const FITS: [(Filling, &str); 6] = [
    (Filling::Whole, "fit_whole"),
    (Filling::Reaching, "fit_reaching"),
    (Filling::Across, "fit_across"),
    (Filling::Upwards, "fit_upwards"),
    (Filling::Stretched, "fit_stretched"),
    (Filling::Covering, "fit_covering"),
];

impl ContentsTools<'_> {
    /// Draws what changes in a piece of the contents, besides its place and its look, and tells whether it shows something
    /// else or goes to another layer, where nobody knows whether it is seen.
    pub fn show_piece(
        &self,
        ui: &mut Ui,
        name: &str,
        contents: &mut ScreenContents,
        PieceSurroundings {
            layers,
            library,
            shelf,
            follows_choices,
            world,
        }: PieceSurroundings,
    ) -> bool {
        let mut is_lost = false;
        Grid::new("added piece").num_columns(2).show(ui, |ui| {
            if let Some(piece) = contents.pieces.get_mut(name) {
                is_lost = self.show_shown(ui, piece, library, shelf);
                is_lost |= self.show_layer_of(ui, piece, layers);
                self.show_room(ui, piece);
            }
            self.show_followed(ui, name, contents, world);
            if follows_choices {
                self.show_choice(ui, name, contents);
            }
        });
        is_lost
    }

    fn show_layer_of(&self, ui: &mut Ui, piece: &mut AddedPiece, layers: &[LayerPlace]) -> bool {
        let layers = layers
            .iter()
            .map(|layer| (layer.clone(), layer_label(layer, self.texts)));
        let layers: Vec<_> = layers.collect();
        let is_moved = self.line(ui, "layer", |ui| {
            self.choose(ui, "piece layer", &layers, &mut piece.layer)
        });
        self.line(ui, "rank", |ui| self.show_rank(ui, &mut piece.order));
        is_moved
    }

    /// Lets the player make the piece go along with another one, from where it is.
    fn show_followed(&self, ui: &mut Ui, name: &str, contents: &mut ScreenContents, world: &SpaceScreen) {
        let Some(piece) = contents.pieces.get(name) else {
            return;
        };
        let mut followed = piece.follows.clone();
        let none = (None, self.texts.interface("none").to_owned());
        let others = contents
            .pieces
            .keys()
            .filter(|other| can_follow(contents, name, other));
        let others = others.map(|other| (Some(other.clone()), other.clone()));
        let others: Vec<_> = std::iter::once(none).chain(others).collect();
        let is_other = self.line(ui, "goes_with", |ui| {
            self.choose(ui, "piece followed", &others, &mut followed)
        });
        if is_other {
            let seen = |name: &str| {
                world
                    .root(&ScreenPiece::Added(name.to_owned()))
                    .translation
                    .into()
            };
            follow(contents, name, followed, &seen);
        }
    }

    /// Lets the player put something at a rank, or over everything.
    pub(super) fn show_rank(&self, ui: &mut Ui, order: &mut Option<f32>) {
        let mut is_over = order.is_none();
        if ui
            .checkbox(&mut is_over, self.texts.interface("in_front"))
            .changed()
        {
            *order = (!is_over).then_some(0.0);
        }
        if let Some(rank) = order {
            ui.add(DragValue::new(rank).speed(RANK_SPEED));
        }
    }

    /// What becomes of the piece on a picture of another shape.
    fn show_room(&self, ui: &mut Ui, piece: &mut AddedPiece) {
        let fits = FITS.map(|(fit, title)| (Some(fit), self.texts.interface(title).to_owned()));
        let usual = (None, self.texts.interface("as_its_layer").to_owned());
        let fits: Vec<_> = std::iter::once(usual).chain(fits).collect();
        self.line(ui, "fit", |ui| {
            self.choose(ui, "piece fit", &fits, &mut piece.fit)
        });
        self.line(ui, "side_hold", |ui| {
            let mut hold = piece.hold.unwrap_or_default();
            for (share, axis) in hold.iter_mut().zip(AXES) {
                let share = DragValue::new(share).speed(HOLD_SPEED).range(-1.0..=1.0);
                ui.add(share.prefix(axis));
            }
            piece.hold = Some(hold).filter(|hold| *hold != [0.0; 2]);
        });
    }
}
