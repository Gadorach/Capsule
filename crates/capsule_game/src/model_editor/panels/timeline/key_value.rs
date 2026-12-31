use std::collections::BTreeSet;

use capsule_model::scene::{LayerProperty, MaterialProperty};
use capsule_modelling::movement::{KeyProperty, Moment};
use capsule_modelling::outline::OutlineNode;
use capsule_modelling::session::EditOperation;
use egui::{ComboBox, DragValue, Ui};

use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;
use crate::model_editor::work::property_name;
use crate::panel_look::{colour_of, levels_of};

/// Change of a number for each point the mouse moves by.
const SPEED: f32 = 0.01;
/// Degrees for each point the mouse moves by.
const ANGLE_SPEED: f32 = 0.5;
const DECIMALS: usize = 3;
const IMAGE_WIDTH: f32 = 120.0;

/// Shows what the chosen keys give when they all give the same thing, and changes it.
pub(super) fn show_key_value(ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel) {
    let state = opened.session.state();
    let Some((property, before)) = state.chosen_numbers() else {
        return;
    };
    let is_chosen = |axis: usize| state.keys.keys.iter().any(|key| key.track.axis == axis);
    let axes: Vec<_> = property
        .tracks()
        .map(|track| track.axis)
        .filter(|axis| is_chosen(*axis))
        .collect();
    let mut numbers = before;
    ui.separator();
    ui.weak(property_name(texts, property));
    match property {
        KeyProperty::Material { property, .. } if property.is_colour() => {
            let mut levels = levels_of(numbers);
            if ui.color_edit_button_srgb(&mut levels).changed() {
                numbers = colour_of(levels);
            }
        }
        KeyProperty::Material {
            property: MaterialProperty::Transparency,
            ..
        } => {
            let mut opacity = 1.0 - numbers[0];
            let field = DragValue::new(&mut opacity).range(0.0..=1.0);
            if ui.add(field.speed(SPEED).max_decimals(DECIMALS)).changed() {
                numbers[0] = 1.0 - opacity;
            }
        }
        KeyProperty::Material {
            property:
                MaterialProperty::Layer {
                    property: LayerProperty::Image,
                    ..
                },
            ..
        } => choose_image(ui, texts, opened, &mut numbers[0]),
        KeyProperty::Joint { .. } | KeyProperty::Material { .. } => {
            for axis in axes {
                show_number(ui, &mut numbers[axis], property.is_angle());
            }
        }
    }
    if numbers != before {
        opened.go_on("key value", EditOperation::SetKeys(numbers));
        show_keys(opened);
    }
}

/// Goes to the last chosen key, unless the model shows what one of them gives already.
fn show_keys(opened: &mut OpenedModel) {
    let keys = opened.session.state().keys.keys.iter();
    let moments = keys.map(|key| key.moment).collect::<BTreeSet<_>>();
    let is_shown = moments.iter().any(|moment| moment.is_at(opened.timeline.frame));
    if let Some(Moment(last)) = moments.last().filter(|_| !is_shown) {
        opened.timeline.go_to(*last);
    }
}

/// A number, in degrees when it is an angle.
fn show_number(ui: &mut Ui, number: &mut f32, is_angle: bool) {
    let (mut shown, speed) = if is_angle {
        (number.to_degrees(), ANGLE_SPEED)
    } else {
        (*number, SPEED)
    };
    let field = DragValue::new(&mut shown).speed(speed).max_decimals(DECIMALS);
    if ui.add(field).changed() {
        *number = if is_angle { shown.to_radians() } else { shown };
    }
}

/// Chooses an image of the model, by its position.
fn choose_image(ui: &mut Ui, texts: &InterfaceTexts, opened: &OpenedModel, number: &mut f32) {
    let document = opened.document();
    let labels = NodeLabels { texts, document };
    let name = |texture: usize| {
        labels.node(OutlineNode::Texture {
            surface: 0,
            layer: 0,
            texture,
        })
    };
    let mut texture = *number as usize;
    let list = ComboBox::from_id_salt("key image")
        .width(IMAGE_WIDTH)
        .selected_text(name(texture))
        .truncate();
    list.show_ui(ui, |ui| {
        for position in 0..document.textures.len() {
            ui.selectable_value(&mut texture, position, name(position));
        }
    });
    if texture != *number as usize {
        *number = texture as f32;
    }
}
