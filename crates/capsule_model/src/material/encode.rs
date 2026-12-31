use glam::Vec3;

use super::decode::{
    ALPHA_COMBINE_SHIFT, BLEND_FACTOR_ONE, BLEND_FACTOR_OTHER, BLEND_FACTOR_WITHOUT_ALPHA,
    BLEND_FACTOR_WITHOUT_OTHER, BLEND_FACTOR_ZERO, BLEND_KIND_NONE, COLOUR_COMBINE_SHIFT, COLOURS_ALPHA,
    COLOURS_AMBIENT, COLOURS_DIFFUSE, COLOURS_SHININESS, COLOURS_SPECULAR, COORDINATES_REFLECTION,
    MATERIAL_COLOURS, MATERIAL_PIXEL_SETTINGS, MATERIAL_RENDER_FLAGS, MATERIAL_TEXTURES, PIXEL_BLEND_KIND,
    PIXEL_CHANGES_COLOUR, PIXEL_DEPTH_COMPARISON, PIXEL_DESTINATION_FACTOR, PIXEL_FIRST_COMPARISON,
    PIXEL_FLAGS, PIXEL_JOIN, PIXEL_REFERENCES, PIXEL_SECOND_COMPARISON, PIXEL_SOURCE_FACTOR,
    PIXEL_TESTS_DEPTH, PIXEL_WRITES_DEPTH, RENDER_ALPHA_SOURCE_SHIFT, RENDER_ANYWHERE, RENDER_LIT,
    RENDER_NO_DEPTH_WRITE, RENDER_SPECULAR, RENDER_TRANSLUCENT, TARGET_FINAL, TARGET_SPECULAR,
    TEXTURE_AMOUNT, TEXTURE_FLAGS, TEXTURE_IMAGE, TEXTURE_NEXT, TEXTURE_RECOLOURING, TEXTURE_REPEAT,
    TEXTURE_ROTATION_Z, TEXTURE_SCALE, TEXTURE_TRANSLATION, TEXTURE_WRAP,
};
use super::{
    AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, LayerTarget, Material, TextureCoordinates,
    TextureLayer, TexturePlacement,
};
use crate::hsd::ArchiveWriter;

const MATERIAL_SIZE: usize = 0x18;
const COLOURS_SIZE: usize = 0x14;
const PIXEL_SETTINGS_SIZE: usize = 0x0c;
const TEXTURE_SIZE: usize = 0x5c;

/// The first of the flags that tell which textures are used.
const RENDER_FIRST_TEXTURE: u32 = 1 << 4;
/// The opacity is looked at before the depths are, unless the material has a test of its own.
const PIXEL_TESTS_DEPTH_LAST: u8 = 1 << 3;
const BLEND_KIND_MIX: u8 = 1;
const BLEND_KIND_SUBTRACT: u8 = 3;
const BLEND_FACTOR_ALPHA: u8 = 4;
/// The way of writing the pixels that changes nothing of them.
const PIXEL_LOGIC: usize = 0x07;
const LOGIC_COPY: u8 = 3;
const DEPTH_UP_TO: u8 = 3;
const DEPTH_FROM: u8 = 6;
const DEPTH_ALWAYS: u8 = 7;

/// Number of a texture among those of its material.
const TEXTURE_NUMBER: usize = 0x08;
const TEXTURE_SOURCE: usize = 0x0c;
/// The coordinates of the surface, among what the console makes those of a texture from.
const SOURCE_COORDINATES: u32 = 4;
const TEXTURE_ENLARGING: usize = 0x48;
const ENLARGING_SMOOTH: u32 = 1;
const TARGET_DIFFUSE: u32 = 1 << 4;

/// A layer to write, with what is already written that it needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WrittenLayer<'a> {
    /// The layer.
    pub(crate) layer: &'a TextureLayer,
    /// How its image is placed when nothing moves it.
    pub(crate) placement: TexturePlacement,
    /// Where its image is.
    pub(crate) image: usize,
}

/// Writes a material, and tells where it is.
pub(crate) fn encode_material(
    writer: &mut ArchiveWriter,
    material: &Material,
    layers: &[WrittenLayer<'_>],
) -> usize {
    let numbered = (0..).zip(layers);
    let textures: Vec<_> = numbered
        .map(|(number, layer)| encode_layer(writer, number, layer))
        .collect();
    let first = writer.chain(&textures, TEXTURE_NEXT);
    let colours = writer.structure(COLOURS_SIZE);
    for (field, colour) in [
        (COLOURS_AMBIENT, material.ambient),
        (COLOURS_DIFFUSE, material.diffuse),
        (COLOURS_SPECULAR, material.specular),
    ] {
        writer.set(colours + field, colour_bytes(colour));
    }
    writer.set_numbers(colours + COLOURS_ALPHA, &[material.alpha]);
    writer.set_numbers(colours + COLOURS_SHININESS, &[material.shininess]);
    let structure = writer.structure(MATERIAL_SIZE);
    let flags = render_flags(material);
    writer.set(structure + MATERIAL_RENDER_FLAGS, flags.to_be_bytes());
    writer.point_to_any(structure + MATERIAL_TEXTURES, first);
    writer.point(structure + MATERIAL_COLOURS, colours);
    if needs_pixel_settings(material) {
        let settings = encode_pixel_settings(writer, material);
        writer.point(structure + MATERIAL_PIXEL_SETTINGS, settings);
    }
    structure
}

fn render_flags(material: &Material) -> u32 {
    let source = |source: ColourSource| match source {
        ColourSource::Material => 1,
        ColourSource::Vertex => 2,
        ColourSource::Both => 3,
    };
    let textures = (0..material.layers.len()).map(|layer| RENDER_FIRST_TEXTURE << layer);
    let choices = [
        (material.is_lit, RENDER_LIT),
        (material.has_specular, RENDER_SPECULAR),
        (material.depth_test == DepthTest::Anywhere, RENDER_ANYWHERE),
        (material.turn != DrawTurn::First, RENDER_TRANSLUCENT),
        (material.turn == DrawTurn::Last, RENDER_NO_DEPTH_WRITE),
    ];
    let chosen = choices
        .into_iter()
        .filter_map(|(is_chosen, flag)| is_chosen.then_some(flag));
    let sources = source(material.colour_source) | source(material.alpha_source) << RENDER_ALPHA_SOURCE_SHIFT;
    textures.chain(chosen).fold(sources, |flags, flag| flags | flag)
}

/// Whether the flags are not enough to tell how the pixels are written.
fn needs_pixel_settings(material: &Material) -> bool {
    let usual = if material.turn == DrawTurn::First {
        BlendMode::Opaque
    } else {
        BlendMode::Alpha
    };
    material.blend != usual
        || material.writes_depth != (material.turn != DrawTurn::Last)
        || material.alpha_test != AlphaTest::default()
        || material.depth_test == DepthTest::Behind
}

fn encode_pixel_settings(writer: &mut ArchiveWriter, material: &Material) -> usize {
    let settings = writer.structure(PIXEL_SETTINGS_SIZE);
    let is_tested = material.alpha_test != AlphaTest::default();
    let choices = [
        (material.blend != BlendMode::Unseen, PIXEL_CHANGES_COLOUR),
        (!is_tested, PIXEL_TESTS_DEPTH_LAST),
        (material.depth_test != DepthTest::Anywhere, PIXEL_TESTS_DEPTH),
        (material.writes_depth, PIXEL_WRITES_DEPTH),
    ];
    let chosen = choices
        .into_iter()
        .filter_map(|(is_chosen, flag)| is_chosen.then_some(flag));
    let [kind, source, destination] = blend_code(material.blend);
    let [(first, first_reference), (second, second_reference)] = material.alpha_test.comparisons;
    for (field, code) in [
        (PIXEL_FLAGS, chosen.fold(0, |flags, flag| flags | flag)),
        (PIXEL_REFERENCES, first_reference),
        (PIXEL_REFERENCES + 1, second_reference),
        (PIXEL_BLEND_KIND, kind),
        (PIXEL_SOURCE_FACTOR, source),
        (PIXEL_DESTINATION_FACTOR, destination),
        (PIXEL_LOGIC, LOGIC_COPY),
        (
            PIXEL_DEPTH_COMPARISON,
            match material.depth_test {
                DepthTest::InFront => DEPTH_UP_TO,
                DepthTest::Behind => DEPTH_FROM,
                DepthTest::Anywhere => DEPTH_ALWAYS,
            },
        ),
        (PIXEL_FIRST_COMPARISON, code(first)),
        (PIXEL_JOIN, code(material.alpha_test.join)),
        (PIXEL_SECOND_COMPARISON, code(second)),
    ] {
        writer.set(settings + field, [code]);
    }
    settings
}

/// The kind of a way to mix, then its two factors.
const fn blend_code(blend: BlendMode) -> [u8; 3] {
    let (kind, source, destination) = match blend {
        BlendMode::Opaque | BlendMode::Unseen => {
            (BLEND_KIND_NONE, BLEND_FACTOR_ALPHA, BLEND_FACTOR_WITHOUT_ALPHA)
        }
        BlendMode::Alpha => (BLEND_KIND_MIX, BLEND_FACTOR_ALPHA, BLEND_FACTOR_WITHOUT_ALPHA),
        BlendMode::Additive => (BLEND_KIND_MIX, BLEND_FACTOR_ALPHA, BLEND_FACTOR_ONE),
        BlendMode::Sum => (BLEND_KIND_MIX, BLEND_FACTOR_ONE, BLEND_FACTOR_ONE),
        BlendMode::Multiply => (BLEND_KIND_MIX, BLEND_FACTOR_OTHER, BLEND_FACTOR_ZERO),
        BlendMode::MultiplyAlpha => (BLEND_KIND_MIX, BLEND_FACTOR_OTHER, BLEND_FACTOR_WITHOUT_ALPHA),
        BlendMode::Shade => (BLEND_KIND_MIX, BLEND_FACTOR_ZERO, BLEND_FACTOR_WITHOUT_ALPHA),
        BlendMode::Darken => (BLEND_KIND_MIX, BLEND_FACTOR_ZERO, BLEND_FACTOR_WITHOUT_OTHER),
        BlendMode::Subtract => (BLEND_KIND_SUBTRACT, BLEND_FACTOR_ONE, BLEND_FACTOR_ONE),
        BlendMode::Exclusion => (
            BLEND_KIND_MIX,
            BLEND_FACTOR_WITHOUT_OTHER,
            BLEND_FACTOR_WITHOUT_OTHER,
        ),
    };
    [kind, source, destination]
}

fn encode_layer(writer: &mut ArchiveWriter, number: u32, written: &WrittenLayer<'_>) -> usize {
    let &WrittenLayer {
        layer,
        placement,
        image,
    } = written;
    let recolouring = layer.recolouring.map(|recolouring| recolouring.write(writer));
    let texture = writer.structure(TEXTURE_SIZE);
    let coordinates = match layer.coordinates {
        TextureCoordinates::Surface => 0,
        TextureCoordinates::Reflection => COORDINATES_REFLECTION,
    };
    let target = match layer.target {
        LayerTarget::Diffuse => TARGET_DIFFUSE,
        LayerTarget::Specular => TARGET_SPECULAR,
        LayerTarget::Final => TARGET_FINAL,
    };
    let combined = code::<u32, _>(layer.colour) << COLOUR_COMBINE_SHIFT
        | code::<u32, _>(layer.alpha) << ALPHA_COMBINE_SHIFT;
    let [across, down] = layer.wrap.map(code::<u32, _>);
    for (field, word) in [
        (TEXTURE_NUMBER, number),
        (TEXTURE_SOURCE, SOURCE_COORDINATES),
        (TEXTURE_WRAP, across),
        (TEXTURE_WRAP + size_of::<u32>(), down),
        (TEXTURE_FLAGS, coordinates | target | combined),
        (TEXTURE_ENLARGING, ENLARGING_SMOOTH),
    ] {
        writer.set(texture + field, word.to_be_bytes());
    }
    writer.set_numbers(texture + TEXTURE_ROTATION_Z, &[placement.rotation]);
    let scale = [placement.scale.x, placement.scale.y, 1.0];
    writer.set_numbers(texture + TEXTURE_SCALE, &scale);
    writer.set_numbers(texture + TEXTURE_TRANSLATION, &placement.translation.to_array());
    writer.set(
        texture + TEXTURE_REPEAT,
        placement.repeat.to_array().map(|count| count as u8),
    );
    writer.set_numbers(texture + TEXTURE_AMOUNT, &[layer.amount]);
    writer.point(texture + TEXTURE_IMAGE, image);
    writer.point_to_any(texture + TEXTURE_RECOLOURING, recolouring);
    texture
}

/// The first number that is read as a value.
fn code<N, T>(value: T) -> N
where
    N: From<u8>,
    T: From<N> + PartialEq,
{
    let known = (0..=u8::MAX).find(|code| T::from(N::from(*code)) == value);
    N::from(known.unwrap_or_default())
}

/// A colour that is opaque.
pub(super) fn colour_bytes(colour: Vec3) -> [u8; 4] {
    let [red, green, blue] = colour.to_array().map(|channel| {
        let limit = f32::from(u8::MAX);
        (channel.clamp(0.0, 1.0) * limit).round() as u8
    });
    [red, green, blue, u8::MAX]
}
