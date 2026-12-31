use bytemuck::{Pod, Zeroable};
use capsule_model::material::{
    AlphaCombine, ColourCombine, ColourInput, ColourSource, Comparison, Join, LayerTarget, Material,
    Recolouring, TextureCoordinates, TextureLayer,
};
use glam::Vec3;

use crate::enlargement::PictureUse;

/// Most textures a material can have.
pub(crate) const MAXIMUM_LAYERS: usize = 4;

const HIGHEST_REFERENCE: f32 = 255.0;

/// A texture layer as the graphics card reads it.
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct LayerUniform {
    /// Rows of the placement of the coordinates.
    placement: [[f32; 4]; 2],
    coordinates: u32,
    target: u32,
    colour: u32,
    alpha: u32,
    amount: f32,
    is_recoloured: u32,
    /// Whether the texture has holes, whose edges can be drawn again.
    has_holes: u32,
    padding: f32,
    recolouring: RecolouringUniform,
}

/// A change of the colours of a texture as the graphics card reads it.
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct RecolouringUniform {
    /// Colour of each input, then the kind of the input.
    inputs: [[f32; 4]; 4],
    sign: f32,
    bias: f32,
    scale: f32,
    is_clamped: f32,
}

/// The input is the colour that comes with it.
const INPUT_COLOUR: f32 = 0.0;
/// The input is the colour of the texture.
const INPUT_TEXTURE: f32 = 1.0;
/// The input is the opacity of the texture.
const INPUT_TEXTURE_ALPHA: f32 = 2.0;
const HALF_GREY: Vec3 = Vec3::splat(0.5);

/// A material as the graphics card reads it.
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct MaterialUniform {
    diffuse: [f32; 3],
    alpha: f32,
    ambient: [f32; 3],
    shininess: f32,
    specular: [f32; 3],
    colour_source: u32,
    alpha_source: u32,
    is_lit: u32,
    has_specular: u32,
    layer_count: u32,
    comparisons: [u32; 2],
    references: [f32; 2],
    join: u32,
    padding: [u32; 3],
    layers: [LayerUniform; MAXIMUM_LAYERS],
}

impl From<&Material> for MaterialUniform {
    fn from(material: &Material) -> Self {
        let mut layers = [LayerUniform::default(); MAXIMUM_LAYERS];
        for (uniform, layer) in layers.iter_mut().zip(&material.layers) {
            *uniform = layer.into();
        }
        let test = &material.alpha_test;
        Self {
            diffuse: material.diffuse.into(),
            alpha: material.alpha,
            ambient: material.ambient.into(),
            shininess: material.shininess,
            specular: material.specular.into(),
            colour_source: source_code(material.colour_source),
            alpha_source: source_code(material.alpha_source),
            is_lit: material.is_lit.into(),
            has_specular: material.has_specular.into(),
            layer_count: material.layers.len().min(MAXIMUM_LAYERS) as u32,
            comparisons: test
                .comparisons
                .map(|(comparison, _)| comparison_code(comparison)),
            references: test
                .comparisons
                .map(|(_, reference)| f32::from(reference) / HIGHEST_REFERENCE),
            join: join_code(test.join),
            padding: [0; 3],
            layers,
        }
    }
}

impl From<&TextureLayer> for LayerUniform {
    fn from(layer: &TextureLayer) -> Self {
        let [x, y] = [layer.placement.matrix2.row(0), layer.placement.matrix2.row(1)];
        let offset = layer.placement.translation;
        Self {
            placement: [[x.x, x.y, offset.x, 0.0], [y.x, y.y, offset.y, 0.0]],
            coordinates: match layer.coordinates {
                TextureCoordinates::Surface => 0,
                TextureCoordinates::Reflection => 1,
            },
            target: match layer.target {
                LayerTarget::Diffuse => 0,
                LayerTarget::Specular => 1,
                LayerTarget::Final => 2,
            },
            colour: match layer.colour {
                ColourCombine::Keep => 0,
                ColourCombine::AlphaMask => 1,
                ColourCombine::ChannelMask => 2,
                ColourCombine::Blend => 3,
                ColourCombine::Multiply => 4,
                ColourCombine::Replace => 5,
                ColourCombine::Add => 6,
                ColourCombine::Subtract => 7,
            },
            alpha: match layer.alpha {
                AlphaCombine::Keep => 0,
                AlphaCombine::AlphaMask => 1,
                AlphaCombine::Blend => 2,
                AlphaCombine::Multiply => 3,
                AlphaCombine::Replace => 4,
                AlphaCombine::Add => 5,
                AlphaCombine::Subtract => 6,
            },
            amount: layer.amount,
            is_recoloured: layer.recolouring.is_some().into(),
            has_holes: PictureUse::from(layer).has_holes.into(),
            padding: 0.0,
            recolouring: layer.recolouring.as_ref().map(Into::into).unwrap_or_default(),
        }
    }
}

impl From<&Recolouring> for RecolouringUniform {
    fn from(recolouring: &Recolouring) -> Self {
        let [first_register, second_register] = recolouring.registers;
        let input = |input| {
            let (colour, kind) = match input {
                ColourInput::Zero => (Vec3::ZERO, INPUT_COLOUR),
                ColourInput::Half => (HALF_GREY, INPUT_COLOUR),
                ColourInput::One => (Vec3::ONE, INPUT_COLOUR),
                ColourInput::Texture => (Vec3::ZERO, INPUT_TEXTURE),
                ColourInput::TextureAlpha => (Vec3::ZERO, INPUT_TEXTURE_ALPHA),
                ColourInput::Constant => (recolouring.constant, INPUT_COLOUR),
                ColourInput::FirstRegister => (first_register, INPUT_COLOUR),
                ColourInput::SecondRegister => (second_register, INPUT_COLOUR),
            };
            colour.extend(kind).into()
        };
        Self {
            inputs: recolouring.inputs.map(input),
            sign: recolouring.sign,
            bias: recolouring.bias,
            scale: recolouring.scale,
            is_clamped: u8::from(recolouring.is_clamped).into(),
        }
    }
}

const fn source_code(source: ColourSource) -> u32 {
    match source {
        ColourSource::Material => 0,
        ColourSource::Vertex => 1,
        ColourSource::Both => 2,
    }
}

const fn comparison_code(comparison: Comparison) -> u32 {
    match comparison {
        Comparison::Never => 0,
        Comparison::Less => 1,
        Comparison::Equal => 2,
        Comparison::LessOrEqual => 3,
        Comparison::Greater => 4,
        Comparison::NotEqual => 5,
        Comparison::GreaterOrEqual => 6,
        Comparison::Always => 7,
    }
}

const fn join_code(join: Join) -> u32 {
    match join {
        Join::And => 0,
        Join::Or => 1,
        Join::Different => 2,
        Join::Same => 3,
    }
}
