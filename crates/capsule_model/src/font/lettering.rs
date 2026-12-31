use std::sync::Arc;

use ab_glyph::{Font, FontVec, Glyph, GlyphId, PxScale, ScaleFont, point};
use thiserror::Error;

use super::{LetterMask, LetterStyle};
use crate::texture::TextureImage;

/// Places of the mask along each side of a pixel.
const FINENESS: usize = 4;
/// Part of a place that a letter must cover to have it.
const HALF: f32 = 0.5;
/// The letter that gives the height of the others.
const CAPITAL: char = 'H';
/// Any size, only to compare the letter with it.
const TRIAL_SCALE: f32 = 100.0;

/// The file is not a font whose letters have outlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the file is not a font whose letters have outlines")]
pub struct UnreadableFont;

/// A font, and how its letters are drawn.
#[derive(Debug)]
pub struct Lettering {
    font: Arc<FontVec>,
    style: LetterStyle,
    /// Scale at which the capital letters are as high as a pixel of the picture.
    unit: f32,
}

/// Where the letters of a text are, in places of the mask.
struct TextLayout {
    glyphs: Vec<Glyph>,
    /// How many pixels the picture has along each side.
    size: [usize; 2],
    /// How far down the middle of the capital letters is.
    middle: f32,
}

impl Lettering {
    /// Reads a font, `index` being its position in a file that has several.
    ///
    /// # Errors
    /// Fails when the file is not a font, or when it has no capital letters.
    pub fn new(font: Vec<u8>, index: u32, style: LetterStyle) -> Result<Self, UnreadableFont> {
        let font = FontVec::try_from_vec_and_index(font, index).map_err(|_| UnreadableFont)?;
        let trial = font.glyph_id(CAPITAL).with_scale(TRIAL_SCALE);
        let capital = font.outline_glyph(trial).ok_or(UnreadableFont)?;
        let unit = TRIAL_SCALE / capital.px_bounds().height();
        Ok(Self {
            font: Arc::new(font),
            style,
            unit,
        })
    }

    /// The letters of the same font, drawn in another way.
    #[must_use]
    pub fn restyled(&self, style: LetterStyle) -> Self {
        Self {
            font: Arc::clone(&self.font),
            style,
            unit: self.unit,
        }
    }

    /// Whether the font has every letter of a text.
    #[must_use]
    pub fn has(&self, text: &str) -> bool {
        let mut letters = text.chars().filter(|letter| !letter.is_whitespace());
        letters.all(|letter| self.font.glyph_id(letter) != GlyphId::default())
    }

    /// How many pixels wide the picture of a text is, which is much sooner known than drawn.
    #[must_use]
    pub fn width(&self, text: &str) -> usize {
        self.layout(text).size[0]
    }

    fn layout(&self, text: &str) -> TextLayout {
        let LetterStyle {
            weight, slant, edge, ..
        } = self.style;
        let fine = FINENESS as f32;
        let scale = self.unit * self.style.height * fine;
        let font = self.font.as_scaled(PxScale {
            x: scale * self.style.stretch,
            y: scale,
        });
        let around = ((weight + edge) * fine).ceil() + fine;
        let capital = self.style.height * fine;
        let above = font.ascent().max(capital) - capital * HALF;
        let below = capital * HALF - font.descent().min(0.0);
        let half = above.max(below) + around;
        // Leaning letters go beyond the first and the last one.
        let lean = half * slant.abs();
        let mut pen = around + lean;
        let mut glyphs: Vec<Glyph> = Vec::new();
        for letter in text.chars() {
            let id = font.glyph_id(letter);
            if let Some(last) = glyphs.last() {
                pen += font.kern(last.id, id);
            }
            glyphs.push(id.with_scale_and_position(font.scale(), point(pen, half + capital * HALF)));
            pen += font.h_advance(id) + self.style.spacing * fine;
        }
        let pixels = |length: f32| (length / fine).ceil().max(1.0) as usize;
        TextLayout {
            glyphs,
            size: [pen + around + lean, half * 2.0].map(pixels),
            middle: half,
        }
    }

    /// The picture of a text, with nothing behind the letters.
    ///
    /// The middle of the capital letters is halfway up.
    #[must_use]
    pub fn draw(&self, text: &str) -> TextureImage {
        let TextLayout {
            glyphs,
            size: [width, height],
            middle,
        } = self.layout(text);
        let mut mask = LetterMask::new(width * FINENESS, height * FINENESS);
        let outlines = glyphs
            .into_iter()
            .filter_map(|glyph| self.font.outline_glyph(glyph));
        for outline in outlines {
            let corner = outline.px_bounds().min;
            outline.draw(|x, y, share| {
                let place = [corner.x + x as f32, corner.y + y as f32];
                if share >= HALF && place.iter().all(|&side| side >= 0.0) {
                    mask.cover(place[0] as usize, place[1] as usize);
                }
            });
        }
        let [weight, edge] = [self.style.weight, self.style.edge].map(|side| side * FINENESS as f32);
        let letters = mask.widened(weight);
        let whole = letters.widened(edge);
        self.paint([&letters, &whole], [width, height], middle)
    }

    /// Colours the letters and what is around them, given with it.
    fn paint(
        &self,
        [letters, whole]: [&LetterMask; 2],
        [width, height]: [usize; 2],
        middle: f32,
    ) -> TextureImage {
        let places = (FINENESS * FINENESS) as f32;
        let mut pixels = Vec::with_capacity(width * height * 4);
        for pixel in 0..width * height {
            let [mut inside, mut covered] = [0.0, 0.0];
            for place in 0..FINENESS * FINENESS {
                let y = (pixel / width * FINENESS + place / FINENESS) as f32;
                let x =
                    (pixel % width * FINENESS + place % FINENESS) as f32 + (y - middle) * self.style.slant;
                let [x, y] = [x, y].map(|side| side.round() as i64);
                inside += f32::from(u8::from(letters.is_covered(x, y)));
                covered += f32::from(u8::from(whole.is_covered(x, y)));
            }
            let share = if covered > 0.0 { inside / covered } else { 0.0 };
            for (own, edge) in self.style.colour.into_iter().zip(self.style.edge_colour) {
                let [own, edge] = [own, edge].map(f32::from);
                pixels.push((edge + (own - edge) * share).round() as u8);
            }
            pixels.push((covered / places * f32::from(u8::MAX)).round() as u8);
        }
        TextureImage::new(width as u32, height as u32, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: &[u8] = include_bytes!("../../../../content/assets/boogaloo.ttf");
    const STYLE: LetterStyle = LetterStyle {
        height: 20.0,
        stretch: 1.0,
        weight: 0.0,
        spacing: 0.0,
        slant: 0.0,
        edge: 2.0,
        colour: [u8::MAX; 3],
        edge_colour: [0, 0, u8::MAX],
    };

    fn drawn(style: LetterStyle, text: &str) -> TextureImage {
        let lettering = Lettering::new(FONT.to_vec(), 0, style).expect("a font");
        lettering.draw(text)
    }

    /// The rows and the columns of a picture where a condition is met by some pixel.
    fn extent(image: &TextureImage, is_met: impl Fn(&[u8]) -> bool) -> [(usize, usize); 2] {
        let places = image
            .pixels
            .chunks(4)
            .enumerate()
            .filter(|(_, pixel)| is_met(pixel));
        let places: Vec<_> = places.map(|(place, _)| place).collect();
        [|place, width| place / width, |place, width| place % width].map(|side: fn(usize, usize) -> usize| {
            let sides = places.iter().map(|&place| side(place, image.width as usize));
            (
                sides.clone().min().expect("a pixel"),
                sides.max().expect("a pixel"),
            )
        })
    }

    #[test]
    fn capital_letters_are_as_high_as_asked_and_halfway_up() {
        let image = drawn(STYLE, "HH");
        let is_mostly_a_letter = |pixel: &[u8]| pixel[0] > u8::MAX / 2;
        let [(top, bottom), _] = extent(&image, is_mostly_a_letter);
        assert!((bottom - top + 1).abs_diff(20) <= 1, "{top} {bottom}");
        assert!((top + bottom + 1).abs_diff(image.height as usize) <= 2);
        let [(outer_top, _), _] = extent(&image, |pixel| pixel[3] > 200);
        assert!((top - outer_top).abs_diff(2) <= 1);
    }

    #[test]
    fn the_same_font_is_drawn_in_another_way() {
        let larger = LetterStyle {
            height: 30.0,
            ..STYLE
        };
        let lettering = Lettering::new(FONT.to_vec(), 0, STYLE).expect("a font");
        assert_eq!(lettering.restyled(larger).draw("HO"), drawn(larger, "HO"));
    }

    #[test]
    fn a_text_is_as_wide_as_its_picture() {
        let leaning = LetterStyle {
            weight: 1.5,
            spacing: 2.0,
            slant: 0.25,
            ..STYLE
        };
        for style in [STYLE, leaning] {
            let lettering = Lettering::new(FONT.to_vec(), 0, style).expect("a font");
            for text in ["", "I", "AVATAR", "a b"] {
                assert_eq!(
                    lettering.width(text),
                    lettering.draw(text).width as usize,
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn a_line_goes_around_the_letters() {
        let image = drawn(STYLE, "I");
        let blue = image
            .pixels
            .chunks(4)
            .filter(|pixel| pixel[..] == [0, 0, u8::MAX, u8::MAX]);
        assert!(blue.count() > 40);
    }

    #[test]
    fn a_stretched_text_is_wider_and_a_leaning_one_has_its_top_on_the_right() {
        let wide = drawn(
            LetterStyle {
                stretch: 2.0,
                ..STYLE
            },
            "HH",
        );
        assert!(wide.width > drawn(STYLE, "HH").width * 3 / 2);
        let image = drawn(LetterStyle { slant: 0.5, ..STYLE }, "I");
        let is_drawn = |pixel: &[u8]| pixel[3] > 200;
        let [(top, bottom), _] = extent(&image, is_drawn);
        let column = |row: usize| {
            let width = image.width as usize;
            let row = &image.pixels[row * width * 4..(row + 1) * width * 4];
            row.chunks(4).position(is_drawn).expect("a pixel")
        };
        assert!(column(top) > column(bottom) + 5);
    }

    #[test]
    fn a_font_tells_the_letters_it_does_not_have() {
        let lettering = Lettering::new(FONT.to_vec(), 0, STYLE).expect("a font");
        assert!(lettering.has("G RED É"));
        assert!(!lettering.has("Gレッド"));
    }

    #[test]
    fn another_file_is_refused() {
        assert_eq!(
            Lettering::new(b"nothing".to_vec(), 0, STYLE).err(),
            Some(UnreadableFont)
        );
    }
}
