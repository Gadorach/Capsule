use capsule_content::asset::AssetReference;
use capsule_content::definition::contents::{AddedLayer, LayerView};
use egui::{DragValue, Grid, Ui};

use super::ContentsTools;
use crate::editor::new_pieces::free_camera;

/// How much a place changes by for each point of the mouse.
const PLACE_SPEED: f32 = 1.0;
/// Degrees that an angle changes by for each point of the mouse.
const ANGLE_SPEED: f32 = 0.5;
/// Frames that a moment changes by for each point of the mouse.
const FRAME_SPEED: f32 = 0.5;
/// How much a position changes by for each point of the mouse.
const POSITION_SPEED: f32 = 0.05;
/// Fields of view a camera can have, in degrees.
const FIELDS_OF_VIEW: std::ops::RangeInclusive<f32> = 1.0..=170.0;
/// The usual one.
const FIELD_OF_VIEW: f32 = 40.0;
const AXES: [&str; 3] = ["X ", "Y ", "Z "];
const DEGREES: &str = "\u{b0}";

/// Where a layer is seen from, whatever its camera is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewKind {
    Flat,
    Scene,
    Free,
}

impl ContentsTools<'_> {
    /// Draws what changes in a layer of the contents.
    pub fn show_layer(&self, ui: &mut Ui, layer: &mut AddedLayer) {
        Grid::new("added layer").num_columns(2).show(ui, |ui| {
            self.line(ui, "rank", |ui| self.show_rank(ui, &mut layer.order));
            self.show_view(ui, &mut layer.view);
            let none = (None, self.texts.interface("none").to_owned());
            let files = self.things.files.iter();
            let files = files.map(|(file, label)| (Some(file.clone()), label.clone()));
            let files: Vec<_> = std::iter::once(none).chain(files).collect();
            self.line(ui, "lights", |ui| {
                self.choose(ui, "layer lights", &files, &mut layer.lights)
            });
        });
    }

    fn show_view(&self, ui: &mut Ui, view: &mut LayerView) {
        let before = match view {
            LayerView::Flat => ViewKind::Flat,
            LayerView::Scene { .. } => ViewKind::Scene,
            LayerView::Free { .. } => ViewKind::Free,
        };
        let mut kind = before;
        let kinds = [
            (ViewKind::Flat, "view_flat"),
            (ViewKind::Scene, "view_scene"),
            (ViewKind::Free, "view_free"),
        ];
        let kinds = kinds.map(|(kind, title)| (kind, self.texts.interface(title).to_owned()));
        self.line(ui, "camera", |ui| {
            self.choose(ui, "layer view", &kinds, &mut kind)
        });
        if kind != before
            && let Some(other) = self.usual_view(kind)
        {
            *view = other;
        }
        match view {
            LayerView::Flat => {}
            LayerView::Scene {
                scene,
                movement,
                frame,
                field_of_view,
            } => {
                self.line(ui, "file", |ui| {
                    self.choose(ui, "layer scene", &self.things.files, scene)
                });
                self.line(ui, "movement", |ui| {
                    ui.add(DragValue::new(movement).speed(POSITION_SPEED));
                    ui.add(DragValue::new(frame).speed(FRAME_SPEED).range(0.0..=f32::MAX));
                });
                self.line(ui, "field_of_view", |ui| {
                    let mut is_own = field_of_view.is_none();
                    if ui
                        .checkbox(&mut is_own, self.texts.interface("original"))
                        .changed()
                    {
                        *field_of_view = (!is_own).then_some(FIELD_OF_VIEW);
                    }
                    if let Some(angle) = field_of_view {
                        show_angle(ui, angle);
                    }
                });
            }
            LayerView::Free {
                eye,
                focus,
                field_of_view,
                roll,
            } => {
                self.line(ui, "position", |ui| show_place(ui, eye));
                self.line(ui, "looks_at", |ui| show_place(ui, focus));
                self.line(ui, "field_of_view", |ui| show_angle(ui, field_of_view));
                self.line(ui, "angle", |ui| {
                    ui.add(DragValue::new(roll).speed(ANGLE_SPEED).suffix(DEGREES))
                });
            }
        }
    }

    /// What a layer is seen from first once the player has chosen a kind, or nothing when no file has a camera.
    fn usual_view(&self, kind: ViewKind) -> Option<LayerView> {
        Some(match kind {
            ViewKind::Flat => LayerView::Flat,
            ViewKind::Scene => LayerView::Scene {
                scene: self
                    .things
                    .files
                    .first()
                    .map(|(file, _): &(AssetReference, _)| file.clone())?,
                movement: 0,
                frame: 0.0,
                field_of_view: None,
            },
            ViewKind::Free => free_camera(),
        })
    }
}

fn show_place(ui: &mut Ui, place: &mut [f32; 3]) {
    for (value, axis) in place.iter_mut().zip(AXES) {
        ui.add(DragValue::new(value).speed(PLACE_SPEED).prefix(axis));
    }
}

fn show_angle(ui: &mut Ui, angle: &mut f32) {
    let angle = DragValue::new(angle).speed(ANGLE_SPEED).suffix(DEGREES);
    ui.add(angle.range(FIELDS_OF_VIEW));
}
