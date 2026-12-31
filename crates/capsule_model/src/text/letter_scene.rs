use glam::{Affine2, Vec2, Vec3};

use crate::DecodeError;
use crate::material::{
    AlphaCombine, BlendMode, ColourCombine, ColourInput, LayerTarget, Material, Recolouring,
    TextureCoordinates, TextureLayer,
};
use crate::scene::{FlatPiece, PictureAnchor, SceneFile, flat_material, flat_scene};
use crate::texture::pixel::Rgba;
use crate::texture::{TextureImage, TextureWrap};

/// Width and height of a letter, in pixels of its picture and in the units of a flat layer.
pub const LETTER_SIZE: f32 = LETTER_PIXELS as f32;

const LETTER_PIXELS: usize = 24;
/// Pixels around each letter that repeat those of its sides, so that a large picture shows nothing of the next letters.
const MARGIN: usize = 2;
const SPACED_LETTER: usize = LETTER_PIXELS + 2 * MARGIN;

/// The material of a letter, from the colours of its inside and of its outline.
#[must_use]
pub fn letter_material(inside: Vec3, outline: Vec3) -> Material {
    flat_material(
        BlendMode::Alpha,
        TextureLayer {
            texture: 0,
            coordinates: TextureCoordinates::Surface,
            placement: Affine2::IDENTITY,
            wrap: [TextureWrap::Clamp; 2],
            target: LayerTarget::Diffuse,
            colour: ColourCombine::Replace,
            alpha: AlphaCombine::Multiply,
            amount: 1.0,
            recolouring: Some(Recolouring {
                inputs: [
                    ColourInput::FirstRegister,
                    ColourInput::Constant,
                    ColourInput::Texture,
                    ColourInput::Zero,
                ],
                constant: inside,
                registers: [outline, Vec3::ZERO],
                sign: 1.0,
                bias: 0.0,
                scale: 1.0,
                is_clamped: true,
            }),
        },
    )
}

/// A scene with a piece for each letter of a picture, its top left corner being at the origin.
pub(super) fn letter_scene(picture: &TextureImage, count: usize) -> Result<SceneFile, DecodeError> {
    let columns = picture.width as usize / LETTER_PIXELS;
    if columns == 0 || picture.height == 0 {
        return Err(DecodeError::MissingLetters);
    }
    let picture = spaced(picture, columns, count.div_ceil(columns));
    let size = picture.counted_size();
    let letters = (0..count).map(|letter| {
        let cell = Vec2::new((letter % columns) as f32, (letter / columns) as f32);
        let corner = cell * SPACED_LETTER as f32 + MARGIN as f32;
        FlatPiece {
            size: Vec2::splat(LETTER_SIZE),
            anchor: PictureAnchor::Corner,
            corners: [corner / size, (corner + LETTER_SIZE) / size],
            material: 0,
        }
    });
    let letters: Vec<_> = letters.collect();
    let materials = vec![letter_material(Vec3::ONE, Vec3::ZERO)];
    Ok(flat_scene(&letters, materials, vec![picture]))
}

/// The picture with a margin around each of its letters.
fn spaced(picture: &TextureImage, columns: usize, rows: usize) -> TextureImage {
    let [width, height] = [picture.width as usize, picture.height as usize];
    let from = |place: usize, length: usize| {
        let inside = (place % SPACED_LETTER)
            .saturating_sub(MARGIN)
            .min(LETTER_PIXELS - 1);
        (place / SPACED_LETTER * LETTER_PIXELS + inside).min(length - 1)
    };
    let [spaced_width, spaced_height] = [columns, rows].map(|letters| letters * SPACED_LETTER);
    let (pixels, _): (&[Rgba], _) = picture.pixels.as_chunks();
    let places = (0..spaced_height).flat_map(|y| (0..spaced_width).map(move |x| [x, y]));
    let spaced = places.flat_map(|[x, y]| pixels[from(y, height) * width + from(x, width)]);
    TextureImage::new(spaced_width as u32, spaced_height as u32, spaced.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL_SIZE: usize = size_of::<Rgba>();

    #[test]
    fn a_letter_has_nothing_of_the_next_ones_around_it() {
        let [width, height] = [2 * LETTER_PIXELS, LETTER_PIXELS];
        let shade = |place: usize| if place % width < LETTER_PIXELS { 0 } else { u8::MAX };
        let pixels = (0..width * height).flat_map(|place| [shade(place); PIXEL_SIZE]);
        let picture = TextureImage::new(width as u32, height as u32, pixels.collect());
        let scene = letter_scene(&picture, 2).expect("a picture with two letters");
        let sheet = &scene.model.textures[0];
        let row = &sheet.pixels[..2 * SPACED_LETTER * PIXEL_SIZE];
        let (first, second) = row.split_at(SPACED_LETTER * PIXEL_SIZE);
        assert!(first.iter().all(|channel| *channel == 0));
        assert!(second.iter().all(|channel| *channel == u8::MAX));
        let corner = scene.model.meshes[1].vertices[0].coordinates * sheet.counted_size();
        assert_eq!(corner, Vec2::new((SPACED_LETTER + MARGIN) as f32, MARGIN as f32));
    }

    #[test]
    fn a_picture_without_any_letter_is_refused() {
        let picture = TextureImage::new(1, 1, vec![0; PIXEL_SIZE]);
        assert!(matches!(
            letter_scene(&picture, 1),
            Err(DecodeError::MissingLetters)
        ));
    }
}
