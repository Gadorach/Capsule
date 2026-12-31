use capsule_model::material::{
    AlphaCombine, ColourCombine, ColourInput, LayerTarget, Recolouring, TextureCoordinates, TextureLayer,
    TexturePlacement,
};
use capsule_model::scene::{LayerProperty, MaterialProperty};
use capsule_model::texture::TextureWrap;
use glam::{Vec2, Vec3};

use super::look_titles::{
    alpha_combine_title, colour_combine_title, coordinates_title, target_title, wrap_title,
};
use super::moving_look::MovingLook;
use super::property_rows::{PropertyRows, SHARE_SPEED};
use crate::model_editor::work::layer_title;

/// Numbers of a place on an image.
const PLANE: usize = 2;
const COORDINATES: [TextureCoordinates; 2] = [TextureCoordinates::Surface, TextureCoordinates::Reflection];
const WRAPS: [TextureWrap; 3] = [TextureWrap::Repeat, TextureWrap::Mirror, TextureWrap::Clamp];
const TARGETS: [LayerTarget; 3] = [LayerTarget::Diffuse, LayerTarget::Specular, LayerTarget::Final];
const COLOURS: [ColourCombine; 8] = [
    ColourCombine::Multiply,
    ColourCombine::Replace,
    ColourCombine::AlphaMask,
    ColourCombine::ChannelMask,
    ColourCombine::Blend,
    ColourCombine::Add,
    ColourCombine::Subtract,
    ColourCombine::Keep,
];
const ALPHAS: [AlphaCombine; 7] = [
    AlphaCombine::Keep,
    AlphaCombine::Multiply,
    AlphaCombine::Replace,
    AlphaCombine::AlphaMask,
    AlphaCombine::Blend,
    AlphaCombine::Add,
    AlphaCombine::Subtract,
];

/// A texture of a material whose properties are drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct ShownLayer {
    /// Its position in the material.
    pub(super) position: usize,
    /// How it is placed when it does not move.
    pub(super) placement: TexturePlacement,
    /// How many images the model has.
    pub(super) count: usize,
}

impl ShownLayer {
    /// Draws how an image is put on a surface, and changes it.
    pub(super) fn show(
        self,
        rows: &mut PropertyRows,
        layer: &mut TextureLayer,
        look: &mut MovingLook,
        name: impl Fn(usize) -> String,
    ) {
        let image = [layer.texture as f32, 0.0, 0.0];
        let changed = look.show(rows, self.has(LayerProperty::Image), image, |rows, numbers| {
            let mut texture = numbers[0] as usize;
            rows.position("image", &mut texture, 0..self.count, name);
            numbers[0] = texture as f32;
        });
        if let Some([texture, ..]) = changed {
            layer.texture = texture as usize;
        }
        rows.choice(
            "coordinates",
            &mut layer.coordinates,
            &COORDINATES,
            coordinates_title,
        );
        self.show_placement(rows, layer, look);
        let [across, down] = &mut layer.wrap;
        rows.choice("wrap_across", across, &WRAPS, wrap_title);
        rows.choice("wrap_down", down, &WRAPS, wrap_title);
        rows.choice("layer_target", &mut layer.target, &TARGETS, target_title);
        rows.choice("colour", &mut layer.colour, &COLOURS, colour_combine_title);
        rows.choice("opacity", &mut layer.alpha, &ALPHAS, alpha_combine_title);
        let amount = [layer.amount, 0.0, 0.0];
        let changed = look.show(rows, self.has(LayerProperty::Amount), amount, |rows, numbers| {
            rows.share("amount", &mut numbers[0]);
        });
        if let Some([amount, ..]) = changed {
            layer.amount = amount;
        }
        if let Some(recolouring) = &mut layer.recolouring {
            self.show_colours(rows, recolouring, look);
        }
    }

    /// Draws where the image is, how it is turned and its size.
    fn show_placement(self, rows: &mut PropertyRows, layer: &mut TextureLayer, look: &mut MovingLook) {
        let mut placement = self.placement;
        let position = placement.translation.extend(0.0).to_array();
        let position = look.show(
            rows,
            self.has(LayerProperty::Position),
            position,
            |rows, numbers| {
                rows.numbers("position", &mut numbers[..PLANE], SHARE_SPEED);
            },
        );
        if let Some([across, down, _]) = position {
            placement.translation = Vec2::new(across, down);
        }
        let turn = [placement.rotation, 0.0, 0.0];
        let turn = look.show(rows, self.has(LayerProperty::Rotation), turn, |rows, numbers| {
            rows.angles("rotation", &mut numbers[..1]);
        });
        if let Some([turn, ..]) = turn {
            placement.rotation = turn;
        }
        let size = placement.scale.extend(0.0).to_array();
        let size = look.show(rows, self.has(LayerProperty::Size), size, |rows, numbers| {
            rows.numbers("size", &mut numbers[..PLANE], SHARE_SPEED);
        });
        if let Some([across, down, _]) = size {
            placement.scale = Vec2::new(across, down);
        }
        if placement != self.placement {
            layer.placement = placement.affine();
        }
    }

    /// Draws the colours of the equation that changes those of the image, when it uses them.
    fn show_colours(self, rows: &mut PropertyRows, recolouring: &mut Recolouring, look: &mut MovingLook) {
        let [first, second] = &mut recolouring.registers;
        for (property, input, colour) in [
            (
                LayerProperty::Constant,
                ColourInput::Constant,
                &mut recolouring.constant,
            ),
            (LayerProperty::FirstRegister, ColourInput::FirstRegister, first),
            (LayerProperty::SecondRegister, ColourInput::SecondRegister, second),
        ] {
            if !recolouring.inputs.contains(&input) {
                continue;
            }
            let changed = look.show(rows, self.has(property), colour.to_array(), |rows, numbers| {
                rows.colour(layer_title(property), numbers);
            });
            if let Some(changed) = changed {
                *colour = Vec3::from_array(changed);
            }
        }
    }

    /// Something of this texture, among what a movement changes of the material.
    const fn has(self, property: LayerProperty) -> MaterialProperty {
        MaterialProperty::Layer {
            layer: self.position,
            property,
        }
    }
}
