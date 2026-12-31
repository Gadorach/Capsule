use capsule_model::material::{
    BlendMode, ColourSource, Comparison, DepthTest, DrawTurn, Material, TextureLayer,
};
use capsule_model::scene::MaterialProperty;
use capsule_modelling::outline::OutlineNode;
use egui::{Button, CollapsingHeader, Ui};
use glam::Vec3;

use super::layer_properties::ShownLayer;
use super::look_titles::{blend_title, comparison_title, depth_title, source_title, turn_title};
use super::moving_look::MovingLook;
use super::property_rows::PropertyRows;
use super::texture_properties::show_image;
use crate::interface::InterfaceTexts;
use crate::model_editor::files::OpenedQuestion;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;
use crate::model_editor::work::material_title;

const SOURCES: [ColourSource; 3] = [ColourSource::Material, ColourSource::Vertex, ColourSource::Both];
const DEPTHS: [DepthTest; 3] = [DepthTest::InFront, DepthTest::Behind, DepthTest::Anywhere];
const TURNS: [DrawTurn; 3] = [DrawTurn::First, DrawTurn::Middle, DrawTurn::Last];
const COMPARISONS: [Comparison; 8] = [
    Comparison::Always,
    Comparison::Never,
    Comparison::Less,
    Comparison::LessOrEqual,
    Comparison::Equal,
    Comparison::NotEqual,
    Comparison::GreaterOrEqual,
    Comparison::Greater,
];
/// Change of the size of a highlight for each point the mouse moves by.
const SHINE_SPEED: f32 = 0.5;
/// Largest opacity a pixel is compared with.
const FULL: f32 = 255.0;

/// Draws what a material is made of, and changes it, telling which file it needs.
pub(super) fn show_material(
    ui: &mut Ui,
    texts: &InterfaceTexts,
    opened: &mut OpenedModel,
    position: usize,
) -> Option<OpenedQuestion> {
    let shown = opened.document().materials.get(position)?.clone();
    let mut changed = shown.as_ref().clone();
    PropertyRows::show(ui, texts, "material name", |rows| rows.name(&mut changed.name));
    let material = &mut changed.material;
    let mut look = MovingLook::of(opened, position);
    PropertyRows::show(ui, texts, "material properties", |rows| {
        for (property, colour) in [
            (MaterialProperty::Diffuse, &mut material.diffuse),
            (MaterialProperty::Ambient, &mut material.ambient),
        ] {
            show_colour(rows, &mut look, property, colour);
        }
        let transparency = [1.0 - material.alpha, 0.0, 0.0];
        let changed = look.show(
            rows,
            MaterialProperty::Transparency,
            transparency,
            |rows, numbers| {
                let before = 1.0 - numbers[0];
                let mut opacity = before;
                rows.share("opacity", &mut opacity);
                if opacity != before {
                    numbers[0] = 1.0 - opacity;
                }
            },
        );
        if let Some([transparency, ..]) = changed {
            material.alpha = 1.0 - transparency;
        }
        rows.flag("lit", &mut material.is_lit);
        rows.flag("shine", &mut material.has_specular);
        if material.has_specular {
            show_colour(
                rows,
                &mut look,
                MaterialProperty::Specular,
                &mut material.specular,
            );
            rows.number("shine_size", &mut material.shininess, SHINE_SPEED);
            material.shininess = material.shininess.max(0.0);
        }
        rows.choice("blending", &mut material.blend, &BlendMode::ALL, blend_title);
    });
    let mut question = None;
    let removed = show_layers(ui, texts, opened, (position, material, &mut look), &mut question);
    let more = CollapsingHeader::new(texts.interface("more")).id_salt("material more");
    more.show(ui, |ui| show_drawing(ui, texts, material));
    if changed != *shown {
        opened.session.change("material", |state| {
            state.document.change_material(position, changed);
        });
    }
    if let Some(layer) = removed {
        opened.session.end_change();
        opened
            .session
            .change("remove image", |state| state.remove_layer(position, layer));
        opened.session.end_change();
    }
    look.follow(opened);
    question
}

/// Draws one of the colours of a material.
fn show_colour(
    rows: &mut PropertyRows,
    look: &mut MovingLook,
    property: MaterialProperty,
    colour: &mut Vec3,
) {
    let title = material_title(property);
    let changed = look.show(rows, property, colour.to_array(), |rows, numbers| {
        rows.colour(title, numbers);
    });
    if let Some(changed) = changed {
        *colour = Vec3::from_array(changed);
    }
}

/// Draws the images of a material, one over the other, and tells which one is taken away.
fn show_layers(
    ui: &mut Ui,
    texts: &InterfaceTexts,
    opened: &mut OpenedModel,
    (own, material, look): (usize, &mut Material, &mut MovingLook),
    question: &mut Option<OpenedQuestion>,
) -> Option<usize> {
    let document = opened.document().clone();
    let count = document.textures.len();
    let labels = NodeLabels {
        texts,
        document: &document,
    };
    let name = |texture: usize| {
        labels.node(OutlineNode::Texture {
            surface: 0,
            layer: 0,
            texture,
        })
    };
    let mut removed = None;
    for (position, layer) in material.layers.iter_mut().enumerate() {
        let title = format!("{}. {}", position + 1, name(layer.texture));
        let header = CollapsingHeader::new(title)
            .id_salt(("layer", position))
            .default_open(position == 0);
        header.show(ui, |ui| {
            let shown = ShownLayer {
                position,
                placement: MovingLook::placement(opened, own, position),
                count,
            };
            PropertyRows::show(ui, texts, "layer", |rows| shown.show(rows, layer, look, name));
            let texture = layer.texture;
            show_image(ui, opened, texture);
            ui.horizontal(|ui| {
                if ui.button(texts.interface("replace")).clicked() {
                    *question = Some(OpenedQuestion::Replacement(texture));
                }
                if ui.button(texts.interface("delete")).clicked() {
                    removed = Some(position);
                }
            });
        });
    }
    ui.horizontal(|ui| {
        let add = Button::new(texts.interface("add_image"));
        if ui.add_enabled(count > 0, add).clicked() {
            let last = material.layers.last().map_or(0, |layer| layer.texture);
            material.layers.push(TextureLayer::showing(last));
        }
        if ui.button(texts.interface("open_image")).clicked() {
            *question = Some(OpenedQuestion::Addition { material: own });
        }
    });
    removed
}

/// Draws how the pixels of a material are drawn.
fn show_drawing(ui: &mut Ui, texts: &InterfaceTexts, material: &mut Material) {
    PropertyRows::show(ui, texts, "material drawing", |rows| {
        rows.choice(
            "colour_source",
            &mut material.colour_source,
            &SOURCES,
            source_title,
        );
        rows.choice(
            "opacity_source",
            &mut material.alpha_source,
            &SOURCES,
            source_title,
        );
        let (comparison, reference) = &mut material.alpha_test.comparisons[0];
        rows.choice("opacity_test", comparison, &COMPARISONS, comparison_title);
        if *comparison != Comparison::Always {
            let mut share = f32::from(*reference) / FULL;
            let before = share;
            rows.share("opacity_limit", &mut share);
            if share != before {
                *reference = (share * FULL).round() as u8;
            }
        }
        rows.choice("depth_test", &mut material.depth_test, &DEPTHS, depth_title);
        rows.flag("writes_depth", &mut material.writes_depth);
        rows.choice("draw_turn", &mut material.turn, &TURNS, turn_title);
    });
}
