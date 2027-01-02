//! Batch the letters of a message together. The source picture mixes an
//! outline with the ink of each letter. Recolour only the glyphs in this
//! message, never a full Japanese character set for each palette entry.
use super::{Batch, Texture, opengl, transform};
use capsule_content::definition::{LetterColour, PaletteDefinition};
use capsule_model::text::{LETTER_SIZE, TextFile, TextToken};
use std::cell::RefCell;

const SIDE: usize = LETTER_SIZE as usize;
const TILE: usize = 32;
const COLUMNS: usize = 8;
const WIDTH: usize = TILE * COLUMNS;
const FLAT_WIDTH: f32 = 544. * capsule_model::scene::Framing::ORIGINAL_ASPECT_RATIO;
const FLAT_X: f32 = FLAT_WIDTH / capsule_screen::board::FLAT_SIZE.x;
const FLAT_Y: f32 = 544. / capsule_screen::board::FLAT_SIZE.y;

fn flat_origin([x, y]: [f32; 2], anchor: f32) -> [f32; 2] {
    let inset = (960. - FLAT_WIDTH) * (1. + anchor) * 0.5;
    [x * FLAT_X + inset, y * FLAT_Y]
}

#[cfg(test)]
#[test]
fn flat_text_keeps_the_authored_line_centres_and_side_anchors() {
    assert_eq!(flat_origin([320., 224.], 0.), [480., 272.]);
    assert_eq!(flat_origin([0., 0.], -1.), [0., 0.]);
    assert_eq!(flat_origin([640., 448.], 1.), [960., 544.]);
    // lesson.toml centres all three text blocks 332 units from the top.
    for (top, lines) in [(320., 1.), (308., 2.), (296., 3.)] {
        let centre = flat_origin([352., top], 0.)[1] + lines * LETTER_SIZE * FLAT_Y / 2.;
        assert!((centre - 403.143).abs() < 0.01);
    }
}

// Unrecognised message colours fall back to plain outlined text.
const PLAIN: LetterColour = LetterColour {
    inside: [1.; 3],
    outline: [0.; 3],
};

pub fn width(words: &[TextToken], spacing: f32) -> f32 {
    words
        .split(|t| *t == TextToken::Line)
        .map(|line| {
            line.iter()
                .filter(|t| matches!(t, TextToken::Letter(_) | TextToken::Space | TextToken::HalfSpace))
                .count()
        })
        .max()
        .unwrap_or(0) as f32
        * spacing
}

pub struct Letters {
    texture: Texture,
    // Position in columns and lines, and the top-left UV.
    glyphs: Vec<(f32, f32, f32, f32)>,
    batch: RefCell<Batch>,
    height: usize,
}

impl Letters {
    /// The 3D menu's material table is distinct from the message palette.
    /// These are the inside/outline pairs at +32 of each 40-byte entry.
    pub fn garage(file: &TextFile, words: &[TextToken], spacing: f32, material: usize) -> Self {
        let (inside, outline) = match material {
            37 => (0xdfdfdf, 0x5b0600),
            38 => (0xdfdfdf, 0x003c2f),
            39 => (0xdfdfdf, 0x00053c),
            40 => (0xdfdfdf, 0x693802),
            41 => (0x808080, 0x141414),
            42 => (0x964123, 0xeec69f),
            _ => unreachable!("garage list material"),
        };
        let rgb = |n: u32| [16, 8, 0].map(|shift| ((n >> shift) & 255u32) as f32 / 255.);
        let palette = PaletteDefinition {
            colours: vec![LetterColour {
                inside: rgb(inside),
                outline: rgb(outline),
            }],
        };
        Self::new(file, &palette, words, spacing, 0)
    }
    pub fn new(
        file: &TextFile,
        palette: &PaletteDefinition,
        words: &[TextToken],
        spacing: f32,
        initial: usize,
    ) -> Self {
        let model = &file.scene.model;
        let image = &model.textures[0];
        let mut glyphs = Vec::new();
        let mut indices = std::collections::BTreeMap::new();
        let mut ink = initial;
        let (mut x, mut y) = (0., 0.);
        for &token in words {
            match token {
                TextToken::Letter(id) => {
                    if id < model.meshes.len() {
                        let next = indices.len();
                        let tile = *indices.entry((id, ink)).or_insert(next);
                        glyphs.push((
                            x,
                            y,
                            (tile % COLUMNS * TILE + 1) as f32,
                            (tile / COLUMNS * TILE + 1) as f32,
                        ));
                    }
                    x += spacing;
                }
                TextToken::Line => {
                    x = 0.;
                    y += 1.;
                }
                TextToken::Colour(c) => ink = c.unwrap_or(initial),
                TextToken::Space => x += spacing,
                TextToken::HalfSpace => x += spacing * 0.5,
                TextToken::Variable(_) => {}
            }
        }
        let height = TILE * indices.len().div_ceil(COLUMNS).max(1).next_power_of_two();
        let mut pixels = vec![0u8; WIDTH * height * 4];
        for ((id, ink), tile) in indices {
            let colour = palette.colours.get(ink).unwrap_or(&PLAIN);
            let source = model.meshes[id].vertices[0].coordinates * image.counted_size();
            let (sx, sy) = (source.x.round() as usize, source.y.round() as usize);
            let (dx, dy) = (tile % COLUMNS * TILE + 1, tile / COLUMNS * TILE + 1);
            let stride = image.width as usize;
            if sx + SIDE > stride || sy + SIDE > image.height as usize {
                continue;
            }
            for row in 0..SIDE {
                let source = ((sy + row) * stride + sx) * 4;
                let dest = ((dy + row) * WIDTH + dx) * 4;
                for col in (0..SIDE * 4).step_by(4) {
                    let src = &image.pixels[source + col..][..4];
                    let dst = &mut pixels[dest + col..][..4];
                    for c in 0..3 {
                        dst[c] = (colour.outline[c] * (255 - src[c]) as f32
                            + colour.inside[c] * src[c] as f32
                            + 0.5) as u8;
                    }
                    dst[3] = src[3];
                }
            }
        }
        let texture = Texture::new(WIDTH as u32, height as u32, &pixels);
        Self {
            texture,
            glyphs,
            height,
            batch: Default::default(),
        }
    }
    pub fn draw(&self, shown: usize, [left, top]: [f32; 2], size: f32, advance: f32) {
        self.draw_scaled(shown, [left, top], [size, size], advance);
    }

    /// Story text and lesson panels use Capsule's 640×448 flat layer
    /// inside a 4:3 picture. Its horizontal and vertical units differ.
    /// The anchor is -1 for the left edge, 0 for centre and 1 for right.
    pub fn draw_flat(&self, shown: usize, origin: [f32; 2], size: f32, advance: f32, anchor: f32) {
        self.draw_scaled(
            shown,
            flat_origin(origin, anchor),
            [size * FLAT_X, size * FLAT_Y],
            advance * FLAT_X,
        );
    }

    fn draw_scaled(&self, shown: usize, [left, top]: [f32; 2], [sx, sy]: [f32; 2], advance: f32) {
        let mut batch = self.batch.borrow_mut();
        batch.vertices.clear();
        batch.indices.clear();
        batch.texture = self.texture.0;
        let h = self.height as f32;
        let width = LETTER_SIZE * sx;
        let height = LETTER_SIZE * sy;
        for &(x, y, u, v) in self.glyphs.iter().take(shown.min(16383)) {
            batch.quad(
                [left + x * advance, top + y * height, width, height],
                [
                    u / WIDTH as f32,
                    v / h,
                    LETTER_SIZE / WIDTH as f32,
                    LETTER_SIZE / h,
                ],
                [255; 4],
            );
        }
        let ortho = opengl::orthographic(0., 960., 544., 0., -1., 1.);
        unsafe { transform(ortho.to_cols_array().as_ptr(), 0) }
        batch.draw();
    }
}
