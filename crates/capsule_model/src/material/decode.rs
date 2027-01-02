use std::collections::HashMap;
use std::iter::successors;

use glam::{Vec2, Vec3};

use super::{
    AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, LayerTarget, Material, Recolouring,
    TextureCoordinates, TextureLayer, TexturePlacement,
};
use crate::DecodeError;
use crate::hsd::Archive;
use crate::texture::{ImageKey, TextureImage, TextureWrap, decode};

pub(super) const MATERIAL_RENDER_FLAGS: usize = 0x04;
pub(super) const MATERIAL_TEXTURES: usize = 0x08;
pub(super) const MATERIAL_COLOURS: usize = 0x0c;
pub(super) const MATERIAL_PIXEL_SETTINGS: usize = 0x14;

pub(super) const COLOURS_AMBIENT: usize = 0x00;
pub(super) const COLOURS_DIFFUSE: usize = 0x04;
pub(super) const COLOURS_SPECULAR: usize = 0x08;
pub(super) const COLOURS_ALPHA: usize = 0x0c;
pub(super) const COLOURS_SHININESS: usize = 0x10;

const RENDER_COLOUR_SOURCE_MASK: u32 = 0x3;
pub(super) const RENDER_LIT: u32 = 1 << 2;
pub(super) const RENDER_SPECULAR: u32 = 1 << 3;
pub(super) const RENDER_ALPHA_SOURCE_SHIFT: u32 = 13;
const RENDER_ALPHA_SOURCE_MASK: u32 = 0x3;
pub(super) const RENDER_ANYWHERE: u32 = 1 << 27;
pub(super) const RENDER_NO_DEPTH_WRITE: u32 = 1 << 29;
pub(super) const RENDER_TRANSLUCENT: u32 = 1 << 30;

pub(super) const PIXEL_FLAGS: usize = 0x00;
pub(super) const PIXEL_REFERENCES: usize = 0x01;
pub(super) const PIXEL_BLEND_KIND: usize = 0x04;
pub(super) const PIXEL_SOURCE_FACTOR: usize = 0x05;
pub(super) const PIXEL_DESTINATION_FACTOR: usize = 0x06;
pub(super) const PIXEL_DEPTH_COMPARISON: usize = 0x08;
pub(super) const PIXEL_FIRST_COMPARISON: usize = 0x09;
pub(super) const PIXEL_JOIN: usize = 0x0a;
pub(super) const PIXEL_SECOND_COMPARISON: usize = 0x0b;
pub(super) const PIXEL_CHANGES_COLOUR: u8 = 1;
pub(super) const PIXEL_TESTS_DEPTH: u8 = 1 << 4;
pub(super) const PIXEL_WRITES_DEPTH: u8 = 1 << 5;
pub(super) const BLEND_KIND_NONE: u8 = 0;
pub(super) const BLEND_FACTOR_ZERO: u8 = 0;
pub(super) const BLEND_FACTOR_ONE: u8 = 1;
/// The colour of the other side: what is behind for the surface, the surface for what is behind.
pub(super) const BLEND_FACTOR_OTHER: u8 = 2;
pub(super) const BLEND_FACTOR_WITHOUT_OTHER: u8 = 3;
pub(super) const BLEND_FACTOR_WITHOUT_ALPHA: u8 = 5;

pub(super) const TEXTURE_NEXT: usize = 0x04;
pub(super) const TEXTURE_ROTATION_Z: usize = 0x18;
pub(super) const TEXTURE_SCALE: usize = 0x1c;
pub(super) const TEXTURE_TRANSLATION: usize = 0x28;
pub(super) const TEXTURE_WRAP: usize = 0x34;
pub(super) const TEXTURE_REPEAT: usize = 0x3c;
pub(super) const TEXTURE_FLAGS: usize = 0x40;
pub(super) const TEXTURE_AMOUNT: usize = 0x44;
pub(super) const TEXTURE_IMAGE: usize = 0x4c;
const TEXTURE_PALETTE: usize = 0x50;
pub(super) const TEXTURE_RECOLOURING: usize = 0x58;

const COORDINATES_MASK: u32 = 0xf;
pub(super) const COORDINATES_REFLECTION: u32 = 1;
pub(super) const TARGET_SPECULAR: u32 = 1 << 5;
pub(super) const TARGET_FINAL: u32 = 1 << 7;
pub(super) const COLOUR_COMBINE_SHIFT: u32 = 16;
pub(super) const ALPHA_COMBINE_SHIFT: u32 = 20;
const COMBINE_MASK: u32 = 0xf;

const DEFAULT_COLOUR: Vec3 = Vec3::splat(0.8);

/// Where the parts of a texture are in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct TextureSource {
    /// Position of the image.
    pub(crate) image: usize,
    /// Position of its palette, if it needs one.
    pub(crate) palette: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageSharing {
    Original,
    Compressed,
    All,
}

/// Decodes materials and the textures they share, each only once.
pub(crate) struct MaterialDecoder<'a> {
    archive: &'a Archive<'a>,
    pub(crate) materials: Vec<Material>,
    pub(crate) textures: Vec<TextureImage>,
    material_positions: HashMap<Option<usize>, usize>,
    texture_positions: HashMap<TextureSource, usize>,
    pub(crate) sharing: ImageSharing,
    shared_images: HashMap<ImageKey, usize>,
}

impl<'a> MaterialDecoder<'a> {
    pub(crate) fn new(archive: &'a Archive<'a>) -> Self {
        Self {
            archive,
            materials: Vec::new(),
            textures: Vec::new(),
            material_positions: HashMap::new(),
            texture_positions: HashMap::new(),
            sharing: ImageSharing::Original,
            shared_images: HashMap::new(),
        }
    }

    /// Where the materials are in the file, by their positions in it, one that the file does not have being left out.
    pub(crate) fn material_offsets(&self) -> impl Iterator<Item = (usize, usize)> {
        let materials = self.material_positions.iter();
        materials.filter_map(|(offset, position)| Some(((*offset)?, *position)))
    }

    /// Where the images of the textures are in the file, with the position of each one.
    pub(crate) fn image_offsets(&self) -> impl Iterator<Item = (usize, usize)> {
        let textures = self.texture_positions.iter();
        textures.map(|(source, position)| (source.image, *position))
    }

    /// Returns the position of the material described at `offset`, decoding it the first time.
    pub(crate) fn material(&mut self, offset: Option<usize>) -> Result<usize, DecodeError> {
        if let Some(&position) = self.material_positions.get(&offset) {
            return Ok(position);
        }
        let material = match offset {
            Some(offset) => self.decode_material(offset)?,
            None => plain_material(),
        };
        self.materials.push(material);
        let position = self.materials.len() - 1;
        self.material_positions.insert(offset, position);
        Ok(position)
    }

    /// The textures of the material described at `offset`, in the order of its layers.
    pub(crate) fn layer_offsets(&self, offset: usize) -> Vec<usize> {
        let textures = successors(self.archive.pointer(offset + MATERIAL_TEXTURES), |&texture| {
            self.archive.pointer(texture + TEXTURE_NEXT)
        });
        textures
            .filter(|&texture| self.archive.pointer(texture + TEXTURE_IMAGE).is_some())
            .collect()
    }

    fn decode_material(&mut self, offset: usize) -> Result<Material, DecodeError> {
        let data = self.archive.data();
        let flags = data.u32(offset + MATERIAL_RENDER_FLAGS)?;
        let is_translucent = flags & RENDER_TRANSLUCENT != 0;
        let mut material = Material {
            colour_source: (flags & RENDER_COLOUR_SOURCE_MASK).into(),
            alpha_source: alpha_source(flags),
            is_lit: flags & RENDER_LIT != 0,
            has_specular: flags & RENDER_SPECULAR != 0,
            blend: if is_translucent {
                BlendMode::Alpha
            } else {
                BlendMode::Opaque
            },
            turn: draw_turn(flags),
            depth_test: if flags & RENDER_ANYWHERE == 0 {
                DepthTest::InFront
            } else {
                DepthTest::Anywhere
            },
            writes_depth: flags & RENDER_NO_DEPTH_WRITE == 0,
            culling: None,
            ..plain_material()
        };
        if let Some(colours) = self.archive.pointer(offset + MATERIAL_COLOURS) {
            material.ambient = self.colour(colours + COLOURS_AMBIENT)?;
            material.diffuse = self.colour(colours + COLOURS_DIFFUSE)?;
            material.specular = self.colour(colours + COLOURS_SPECULAR)?;
            material.alpha = data.f32(colours + COLOURS_ALPHA)?;
            material.shininess = data.f32(colours + COLOURS_SHININESS)?;
        }
        if let Some(settings) = self.archive.pointer(offset + MATERIAL_PIXEL_SETTINGS) {
            let pixels = data.u8(settings + PIXEL_FLAGS)?;
            // Without the test, the depths are left as they are too.
            let tests_depth = pixels & PIXEL_TESTS_DEPTH != 0;
            material.depth_test = if tests_depth {
                data.u8(settings + PIXEL_DEPTH_COMPARISON)?.into()
            } else {
                DepthTest::Anywhere
            };
            material.writes_depth = tests_depth && pixels & PIXEL_WRITES_DEPTH != 0;
            material.blend = match data.u8(settings + PIXEL_BLEND_KIND)? {
                _ if pixels & PIXEL_CHANGES_COLOUR == 0 => BlendMode::Unseen,
                BLEND_KIND_NONE => BlendMode::Opaque,
                _ => blend_mode(
                    data.u8(settings + PIXEL_SOURCE_FACTOR)?,
                    data.u8(settings + PIXEL_DESTINATION_FACTOR)?,
                ),
            };
            material.alpha_test = AlphaTest {
                comparisons: [
                    (
                        data.u8(settings + PIXEL_FIRST_COMPARISON)?.into(),
                        data.u8(settings + PIXEL_REFERENCES)?,
                    ),
                    (
                        data.u8(settings + PIXEL_SECOND_COMPARISON)?.into(),
                        data.u8(settings + PIXEL_REFERENCES + 1)?,
                    ),
                ],
                join: data.u8(settings + PIXEL_JOIN)?.into(),
            };
        }
        for texture in self.layer_offsets(offset) {
            material.layers.push(self.decode_layer(texture)?);
        }
        Ok(material)
    }

    fn colour(&self, offset: usize) -> Result<Vec3, DecodeError> {
        let [red, green, blue, _] = self.archive.data().u32(offset)?.to_be_bytes();
        Ok(Vec3::new(red.into(), green.into(), blue.into()) / f32::from(u8::MAX))
    }

    /// Where the image of the texture described at `offset` is.
    pub(crate) fn source(&self, offset: usize) -> Result<TextureSource, DecodeError> {
        Ok(TextureSource {
            image: self
                .archive
                .pointer(offset + TEXTURE_IMAGE)
                .ok_or(DecodeError::MissingField {
                    structure: "texture",
                    offset,
                    field: "image",
                })?,
            palette: self.archive.pointer(offset + TEXTURE_PALETTE),
        })
    }

    fn decode_layer(&mut self, offset: usize) -> Result<TextureLayer, DecodeError> {
        let data = self.archive.data();
        let flags = data.u32(offset + TEXTURE_FLAGS)?;
        let coordinates = if flags & COORDINATES_MASK == COORDINATES_REFLECTION {
            TextureCoordinates::Reflection
        } else {
            TextureCoordinates::Surface
        };
        let target = if flags & TARGET_SPECULAR != 0 {
            LayerTarget::Specular
        } else if flags & TARGET_FINAL != 0 {
            LayerTarget::Final
        } else {
            LayerTarget::Diffuse
        };
        let word = size_of::<u32>();
        let source = self.source(offset)?;
        Ok(TextureLayer {
            texture: self.texture(source)?,
            coordinates,
            placement: self.placement(offset)?.affine(),
            wrap: [
                data.u32(offset + TEXTURE_WRAP)?.into(),
                data.u32(offset + TEXTURE_WRAP + word)?.into(),
            ],
            target,
            colour: ((flags >> COLOUR_COMBINE_SHIFT) & COMBINE_MASK).into(),
            alpha: ((flags >> ALPHA_COMBINE_SHIFT) & COMBINE_MASK).into(),
            amount: data.f32(offset + TEXTURE_AMOUNT)?,
            recolouring: match self.archive.pointer(offset + TEXTURE_RECOLOURING) {
                Some(recolouring) => Recolouring::read(data, recolouring)?,
                None => None,
            },
        })
    }

    /// Returns the position of a texture, decoding it the first time.
    pub(crate) fn texture(&mut self, source: TextureSource) -> Result<usize, DecodeError> {
        if let Some(&position) = self.texture_positions.get(&source) {
            return Ok(position);
        }
        let shared = if self.sharing == ImageSharing::Original {
            None
        } else {
            ImageKey::read(self.archive, source.image, source.palette)
                .filter(|key| self.sharing == ImageSharing::All || key.is_compressed())
                .map(|key| self.shared_images.entry(key))
        };
        if let Some(std::collections::hash_map::Entry::Occupied(entry)) = &shared {
            let position = *entry.get();
            self.texture_positions.insert(source, position);
            return Ok(position);
        }
        self.textures
            .push(decode(self.archive, source.image, source.palette)?);
        let position = self.textures.len() - 1;
        if let Some(entry) = shared {
            entry.or_insert(position);
        }
        self.texture_positions.insert(source, position);
        Ok(position)
    }

    /// Reads how the texture described at `offset` is placed on its surface.
    pub(crate) fn placement(&self, offset: usize) -> Result<TexturePlacement, DecodeError> {
        let data = self.archive.data();
        let pair = |field: usize| -> Result<Vec2, DecodeError> {
            let start = offset + field;
            Ok(Vec2::new(data.f32(start)?, data.f32(start + size_of::<f32>())?))
        };
        let vertical_wrap = TextureWrap::from(data.u32(offset + TEXTURE_WRAP + size_of::<u32>())?);
        Ok(TexturePlacement {
            translation: pair(TEXTURE_TRANSLATION)?,
            scale: pair(TEXTURE_SCALE)?,
            rotation: data.f32(offset + TEXTURE_ROTATION_Z)?,
            repeat: Vec2::new(
                data.u8(offset + TEXTURE_REPEAT)?.into(),
                data.u8(offset + TEXTURE_REPEAT + 1)?.into(),
            ),
            is_mirrored_down: vertical_wrap == TextureWrap::Mirror,
        })
    }
}

/// When a material is drawn, which only its flags tell, whatever its settings change.
const fn draw_turn(flags: u32) -> DrawTurn {
    if flags & RENDER_TRANSLUCENT == 0 {
        DrawTurn::First
    } else if flags & RENDER_NO_DEPTH_WRITE == 0 {
        DrawTurn::Middle
    } else {
        DrawTurn::Last
    }
}

fn alpha_source(flags: u32) -> ColourSource {
    match (flags >> RENDER_ALPHA_SOURCE_SHIFT) & RENDER_ALPHA_SOURCE_MASK {
        // Zero means the opacity follows the origin of the colour.
        0 => (flags & RENDER_COLOUR_SOURCE_MASK).into(),
        source => source.into(),
    }
}

/// The way to mix that has these factors.
fn blend_mode(source: u8, destination: u8) -> BlendMode {
    match (source, destination) {
        (BLEND_FACTOR_ONE, BLEND_FACTOR_ONE) => BlendMode::Sum,
        (_, BLEND_FACTOR_ONE) => BlendMode::Additive,
        (BLEND_FACTOR_OTHER, BLEND_FACTOR_ZERO) => BlendMode::Multiply,
        (BLEND_FACTOR_OTHER, BLEND_FACTOR_WITHOUT_ALPHA) => BlendMode::MultiplyAlpha,
        (BLEND_FACTOR_ZERO, BLEND_FACTOR_WITHOUT_ALPHA) => BlendMode::Shade,
        (BLEND_FACTOR_ZERO, BLEND_FACTOR_WITHOUT_OTHER) => BlendMode::Darken,
        (BLEND_FACTOR_WITHOUT_OTHER, BLEND_FACTOR_WITHOUT_OTHER) => BlendMode::Exclusion,
        _ => BlendMode::Alpha,
    }
}

fn plain_material() -> Material {
    Material {
        diffuse: DEFAULT_COLOUR,
        ambient: DEFAULT_COLOUR,
        specular: Vec3::ZERO,
        alpha: 1.0,
        shininess: 1.0,
        colour_source: ColourSource::Material,
        alpha_source: ColourSource::Material,
        is_lit: true,
        has_specular: false,
        blend: BlendMode::Opaque,
        turn: DrawTurn::First,
        alpha_test: AlphaTest::default(),
        depth_test: DepthTest::InFront,
        writes_depth: true,
        culling: None,
        layers: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::tests_support::build;

    const SETTINGS_OFFSET: u32 = 0x20;

    #[test]
    fn shared_images_keep_distinct_sizes_formats_and_palettes() {
        let mut data = vec![0; 256];
        let mut pointers = Vec::new();
        for (i, (width, height, format)) in [(8u16, 8u16, 8u32), (8, 8, 8), (4, 8, 8), (8, 4, 9)]
            .into_iter()
            .enumerate()
        {
            let start = i * 16;
            pointers.push(start as u32);
            data[start..][..4].copy_from_slice(&192u32.to_be_bytes());
            data[start + 4..][..2].copy_from_slice(&width.to_be_bytes());
            data[start + 6..][..2].copy_from_slice(&height.to_be_bytes());
            data[start + 8..][..4].copy_from_slice(&format.to_be_bytes());
        }
        for (i, (colours, format, count)) in [
            (160u32, 0u32, 2u16),
            (160, 0, 2),
            (164, 0, 2),
            (160, 1, 2),
            (160, 0, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let start = 64 + i * 16;
            pointers.push(start as u32);
            data[start..][..4].copy_from_slice(&colours.to_be_bytes());
            data[start + 4..][..4].copy_from_slice(&format.to_be_bytes());
            data[start + 12..][..2].copy_from_slice(&count.to_be_bytes());
        }
        data[160..168].copy_from_slice(&[255, 0, 255, 255, 255, 32, 255, 64]);
        data[192] = 0x10;
        let bytes = build(&data, &pointers, &[]);
        let archive = Archive::parse(&bytes).unwrap();
        let sources = [(0, 64), (16, 80), (32, 64), (48, 64), (0, 96), (0, 112), (0, 128)];
        for sharing in [
            ImageSharing::Original,
            ImageSharing::Compressed,
            ImageSharing::All,
        ] {
            let mut decoder = MaterialDecoder::new(&archive);
            decoder.sharing = sharing;
            let ids = sources.map(|(image, p)| {
                let palette = Some(p);
                let slot = decoder.texture(TextureSource { image, palette }).unwrap();
                assert_eq!(decoder.textures[slot], decode(&archive, image, palette).unwrap());
                slot
            });
            if sharing == ImageSharing::All {
                assert_eq!(ids, [0, 0, 1, 2, 3, 4, 5]);
            } else {
                assert_eq!(ids, [0, 1, 2, 3, 4, 5, 6]);
            }
        }
    }

    fn material_file(flags: u32, settings: &[u8]) -> Vec<u8> {
        let mut data = vec![0; SETTINGS_OFFSET as usize];
        data[MATERIAL_RENDER_FLAGS..][..4].copy_from_slice(&flags.to_be_bytes());
        data[MATERIAL_PIXEL_SETTINGS..][..4].copy_from_slice(&SETTINGS_OFFSET.to_be_bytes());
        data.extend(settings);
        let pointers = if settings.is_empty() {
            vec![]
        } else {
            vec![MATERIAL_PIXEL_SETTINGS as u32]
        };
        build(&data, &pointers, &[])
    }

    fn decode_file(file: &[u8]) -> Material {
        let archive = Archive::parse(file).expect("valid archive");
        let mut decoder = MaterialDecoder::new(&archive);
        decoder.material(Some(0)).expect("valid material");
        let again = decoder.material(Some(0)).expect("valid material");
        assert_eq!(again, 0, "a material is decoded once");
        decoder.materials.remove(0)
    }

    #[test]
    fn a_translucent_material_without_settings_uses_its_alpha() {
        let material = decode_file(&material_file(RENDER_TRANSLUCENT | RENDER_NO_DEPTH_WRITE, &[]));
        assert_eq!(material.blend, BlendMode::Alpha);
        assert!(!material.writes_depth);
        assert!(!material.is_lit);
    }

    #[test]
    fn pixel_settings_decide_the_blending() {
        let settings = [
            PIXEL_CHANGES_COLOUR,
            0x80,
            0,
            0,
            1,
            4,
            BLEND_FACTOR_ONE,
            0,
            3,
            6,
            0,
            7,
        ];
        let material = decode_file(&material_file(RENDER_TRANSLUCENT | RENDER_LIT, &settings));
        assert_eq!(material.blend, BlendMode::Additive);
        assert_eq!(material.alpha_test.comparisons[0], (6.into(), 0x80));
        assert!(material.is_lit);
        assert_eq!(material.turn, DrawTurn::Middle);
    }

    #[test]
    fn a_material_that_mixes_without_being_translucent_is_drawn_first() {
        let settings = [
            PIXEL_CHANGES_COLOUR,
            0,
            0,
            0,
            1,
            4,
            BLEND_FACTOR_ONE,
            0,
            3,
            6,
            0,
            7,
        ];
        let material = decode_file(&material_file(RENDER_LIT, &settings));
        assert_eq!(material.blend, BlendMode::Additive);
        assert_eq!(material.turn, DrawTurn::First);
    }

    #[test]
    fn a_material_that_leaves_the_colours_only_changes_the_depths() {
        let pixels = PIXEL_TESTS_DEPTH | PIXEL_WRITES_DEPTH;
        let settings = [pixels, 0, 0, 0, BLEND_KIND_NONE, 4, 5, 0, 3, 7, 0, 7];
        let material = decode_file(&material_file(0, &settings));
        assert_eq!(material.blend, BlendMode::Unseen);
        assert!(material.writes_depth);
    }

    #[test]
    fn pixel_settings_decide_how_the_depths_are_used() {
        let decoded = |pixels, comparison| {
            let settings = [pixels, 0, 0, 0, BLEND_KIND_NONE, 4, 5, 0, comparison, 7, 0, 7];
            let material = decode_file(&material_file(0, &settings));
            (material.depth_test, material.writes_depth)
        };
        assert_eq!(decoded(PIXEL_TESTS_DEPTH, 3), (DepthTest::InFront, false));
        assert_eq!(decoded(PIXEL_TESTS_DEPTH, 6), (DepthTest::Behind, false));
        assert_eq!(decoded(PIXEL_WRITES_DEPTH, 3), (DepthTest::Anywhere, false));
    }

    #[test]
    fn a_material_without_settings_can_be_seen_through_everything() {
        let material = decode_file(&material_file(RENDER_ANYWHERE, &[]));
        assert_eq!(material.depth_test, DepthTest::Anywhere);
    }
}
