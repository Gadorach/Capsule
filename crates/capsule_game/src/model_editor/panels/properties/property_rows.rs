use capsule_modelling::movement::KeyPresence;
use egui::{Checkbox, ComboBox, DragValue, Grid, Response, Sense, Shape, Stroke, TextEdit, Ui, vec2};

use crate::interface::InterfaceTexts;
use crate::panel_look::{colour_of, levels_of};

/// Change of a share for each point the mouse moves by.
pub(super) const SHARE_SPEED: f32 = 0.01;
/// Degrees for each point the mouse moves by.
const ANGLE_SPEED: f32 = 0.5;
const DECIMALS: usize = 3;
const FIELD_WIDTH: f32 = 70.0;
/// Width of the button that puts a key.
const KEY_WIDTH: f32 = 16.0;
/// Half the size of its sign.
const KEY_REACH: f32 = 4.5;
const KEY_LINE: f32 = 1.4;

/// The lines of the properties, a title and a value in each one.
pub(super) struct PropertyRows<'a> {
    texts: &'a InterfaceTexts,
    ui: &'a mut Ui,
    /// Whether what is on the next line has keys, when it can have some.
    key: Option<KeyPresence>,
    /// Whether the button of the keys of the last line is clicked.
    is_key_asked: bool,
}

impl PropertyRows<'_> {
    /// Draws lines whose titles are above one another.
    pub(super) fn show(
        ui: &mut Ui,
        texts: &InterfaceTexts,
        name: &str,
        rows: impl FnOnce(&mut PropertyRows),
    ) {
        Grid::new(name).num_columns(2).show(ui, |ui| {
            rows(&mut PropertyRows {
                texts,
                ui,
                key: None,
                is_key_asked: false,
            });
        });
    }

    /// Draws a line that ends with the button of its keys when `key` tells about them, and tells whether it is clicked.
    pub(super) fn with_key(&mut self, key: Option<KeyPresence>, row: impl FnOnce(&mut Self)) -> bool {
        self.key = key;
        self.is_key_asked = false;
        row(self);
        self.key = None;
        self.is_key_asked
    }

    /// Something that cannot be changed.
    pub(super) fn text(&mut self, title: &str, value: impl ToString) {
        self.row(title, |ui, _| {
            ui.label(value.to_string());
        });
    }

    /// The name of something, which has none while it is empty.
    pub(super) fn name(&mut self, name: &mut Option<String>) {
        self.row("name", |ui, _| {
            let mut text = name.clone().unwrap_or_default();
            let field = TextEdit::singleline(&mut text).desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                *name = Some(text).filter(|text| !text.is_empty());
            }
        });
    }

    /// A number, `speed` being its change for each point the mouse moves by.
    pub(super) fn number(&mut self, title: &str, value: &mut f32, speed: f32) {
        self.row(title, |ui, _| {
            let field = DragValue::new(value).speed(speed).max_decimals(DECIMALS);
            ui.add_sized([FIELD_WIDTH, ui.spacing().interact_size.y], field);
        });
    }

    /// A number between 0 and 1.
    pub(super) fn share(&mut self, title: &str, value: &mut f32) {
        self.number(title, value, SHARE_SPEED);
        *value = value.clamp(0.0, 1.0);
    }

    /// Several numbers.
    pub(super) fn numbers(&mut self, title: &str, values: &mut [f32], speed: f32) {
        self.row(title, |ui, _| {
            ui.horizontal(|ui| {
                for value in values {
                    ui.add(DragValue::new(value).speed(speed).max_decimals(DECIMALS));
                }
            });
        });
    }

    /// Angles that are stored in radians.
    pub(super) fn angles(&mut self, title: &str, angles: &mut [f32]) {
        self.row(title, |ui, _| {
            ui.horizontal(|ui| {
                for angle in angles {
                    let mut degrees = angle.to_degrees();
                    let field = DragValue::new(&mut degrees)
                        .speed(ANGLE_SPEED)
                        .max_decimals(DECIMALS);
                    // The angle keeps all of its digits until it is changed.
                    if ui.add(field).changed() {
                        *angle = degrees.to_radians();
                    }
                }
            });
        });
    }

    /// Whether something is so.
    pub(super) fn flag(&mut self, title: &str, is_on: &mut bool) {
        self.row(title, |ui, _| {
            ui.add(Checkbox::without_text(is_on));
        });
    }

    /// A colour.
    pub(super) fn colour(&mut self, title: &str, colour: &mut [f32; 3]) {
        self.row(title, |ui, _| {
            let mut levels = levels_of(*colour);
            if ui.color_edit_button_srgb(&mut levels).changed() {
                *colour = colour_of(levels);
            }
        });
    }

    /// One of some things, by their positions.
    pub(super) fn position(
        &mut self,
        title: &str,
        value: &mut usize,
        among: impl Iterator<Item = usize>,
        name: impl Fn(usize) -> String,
    ) {
        self.row(title, |ui, _| {
            let list = ComboBox::from_id_salt(title)
                .selected_text(name(*value))
                .truncate();
            list.show_ui(ui, |ui| {
                for position in among {
                    ui.selectable_value(value, position, name(position));
                }
            });
        });
    }

    /// One of a few choices, each with the name of its text.
    pub(super) fn choice<T: Copy + PartialEq>(
        &mut self,
        title: &str,
        value: &mut T,
        among: &[T],
        name: impl Fn(T) -> &'static str,
    ) {
        self.row(title, |ui, texts| {
            let list = ComboBox::from_id_salt(title).selected_text(texts.interface(name(*value)));
            list.show_ui(ui, |ui| {
                for choice in among {
                    ui.selectable_value(value, *choice, texts.interface(name(*choice)));
                }
            });
        });
    }

    fn row(&mut self, title: &str, value: impl FnOnce(&mut Ui, &InterfaceTexts)) {
        self.ui.weak(self.texts.interface(title));
        value(self.ui, self.texts);
        if let Some(key) = self.key.take() {
            let title = match key {
                KeyPresence::Here => "delete",
                KeyPresence::Elsewhere | KeyPresence::None => "insert_keys",
            };
            let response = key_button(self.ui, key);
            self.is_key_asked = response.on_hover_text(self.texts.interface(title)).clicked();
        }
        self.ui.end_row();
    }
}

/// A lozenge, which is full on a key and bright when there are keys elsewhere.
fn key_button(ui: &mut Ui, key: KeyPresence) -> Response {
    let size = vec2(KEY_WIDTH, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let visuals = ui.style().interact(&response);
    let bright = ui.visuals().selection.bg_fill;
    let (fill, line) = match key {
        KeyPresence::Here => (bright, bright),
        KeyPresence::Elsewhere => (egui::Color32::TRANSPARENT, bright),
        KeyPresence::None => (egui::Color32::TRANSPARENT, ui.visuals().weak_text_color()),
    };
    let line = if response.hovered() {
        visuals.fg_stroke.color
    } else {
        line
    };
    let corners = [vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0)];
    let corners = corners.map(|corner| rect.center() + corner * KEY_REACH);
    ui.painter().add(Shape::convex_polygon(
        corners.into(),
        fill,
        Stroke::new(KEY_LINE, line),
    ));
    response
}
