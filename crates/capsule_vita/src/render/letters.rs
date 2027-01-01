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
// Match the desktop text reader when a script refers to an ink past the
// end of the disc palette (notably the garage list colours 37 through 42).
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
        let mut batch = self.batch.borrow_mut();
        batch.vertices.clear();
        batch.indices.clear();
        batch.texture = self.texture.0;
        let h = self.height as f32;
        let side = LETTER_SIZE * size;
        for &(x, y, u, v) in self.glyphs.iter().take(shown.min(16383)) {
            batch.quad(
                [left + x * advance, top + y * side, side, side],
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
