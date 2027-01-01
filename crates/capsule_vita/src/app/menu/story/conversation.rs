//! Original speech bubbles have two material looks and a separate
//! animation track that varies the width, in columns of Japanese text.
use super::*;
use crate::render::letters::{Letters, width};

pub(super) const WIDTHS: usize = 41;
const UNIT: f32 = 544. / 480.;
const EXTRA: f32 = 960. - 640. * UNIT;
const EDGE: f32 = (ASPECT - 4. / 3.) * 0.2679492;

#[derive(Deserialize)]
pub(super) struct Settings {
    speakers: Vec<usize>,
    slide: u32,
    bubble: Bubble,
    view: View,
}
#[derive(Deserialize)]
struct View {
    places: Vec<usize>,
    high: usize,
    rise: f32,
    wind: f32,
    turn_back: f32,
}
#[derive(Deserialize)]
struct Bubble {
    wait: u32,
    opening: u32,
    letter: u32,
    depth: f32,
    fewest_lines: usize,
    fewest_columns: f32,
    advance: f32,
    kinds: Vec<Kind>,
}
#[derive(Deserialize)]
struct Kind {
    piece: usize,
    places: [[f32; 4]; 5],
    texts: [[f32; 2]; 5],
    labels: [[f32; 2]; 4],
    names: [[f32; 2]; 4],
}

fn projection() -> Mat4 {
    opengl::perspective(30f32.to_radians(), ASPECT, 10., 3000.)
}

fn shape(width: f32, share: f32) -> usize {
    let size = width * (share * std::f32::consts::FRAC_PI_2).sin();
    ((size * 2.).round() as usize).min(WIDTHS - 1)
}

pub(super) struct Line {
    words: Letters,
    label: Option<(Letters, f32)>,
    width: f32,
    kind: usize,
    seat: Option<usize>,
    pub complete: u32,
    pub exit: u32,
}
impl Line {
    pub(super) fn new(map: &Map, words: &[TextToken], seat: Option<usize>, name: &[TextToken]) -> Self {
        let bubble = &map.scene.bubble;
        let letters = words.iter().filter(|t| matches!(t, TextToken::Letter(_))).count();
        let lines = words.split(|t| *t == TextToken::Line).count();
        let kind = lines
            .saturating_sub(bubble.fewest_lines)
            .min(bubble.kinds.len() - 1);
        let (complete, exit) = if seat.is_some() {
            (
                bubble.wait + bubble.opening + letters as u32 * bubble.letter,
                bubble.opening,
            )
        } else {
            (map.scene.slide, map.scene.slide)
        };
        let right = matches!(seat, Some(2 | 3));
        let draw = |text, colour| Letters::new(&map.messages, &map.palette, text, map.spacing, colour);
        let label = (!name.is_empty() && seat.is_some_and(|s| s < 4))
            .then(|| (draw(name, if right { 16 } else { 15 }), width(name, map.spacing)));
        Self {
            width: width(words, map.spacing),
            words: draw(
                words,
                if seat.is_none() {
                    7
                } else if right {
                    20
                } else {
                    17
                },
            ),
            label,
            kind,
            seat,
            complete,
            exit,
        }
    }
    pub(super) fn draw(&self, map: &Map, age: u32, close: Option<u32>) {
        let camera = projection();
        let Some(seat) = self.seat.filter(|&i| i < 5) else {
            let side = match close {
                Some(start) => -((age - start) as f32 / self.exit as f32),
                None => 1. - (age as f32 / self.exit as f32).min(1.),
            };
            let x = side * (325. + 595. * EDGE);
            map.art.draw(139, 0, at(x, 50., -595.), camera, false);
            for (dx, offset) in [(-108., 0.), (108., 45.)] {
                let turn = (offset - age as f32 * 1.40625).to_radians();
                map.art.draw(
                    140,
                    0,
                    at(x + dx, 50., -594.) * Affine3A::from_rotation_z(turn),
                    camera,
                    false,
                );
            }
            if side == 0. {
                self.words.draw(
                    usize::MAX,
                    [480. - 11. * UNIT * self.width, 140. * UNIT],
                    1.1 * UNIT,
                    22. * UNIT,
                );
            }
            return;
        };
        let bubble = &map.scene.bubble;
        let Some(elapsed) = age.checked_sub(bubble.wait) else {
            return;
        };
        let extension = close.map_or(elapsed.min(bubble.opening), |start| {
            self.exit.saturating_sub(age - start)
        });
        let kind = &bubble.kinds[self.kind];
        let [x, y, rx, ry] = kind.places[seat];
        let right = matches!(seat, 2 | 3);
        let side = if seat == 4 {
            0.
        } else if right {
            1.
        } else {
            -1.
        };
        let key = shape(
            self.width.max(bubble.fewest_columns),
            extension as f32 / bubble.opening as f32,
        );
        let look = usize::from(right);
        let place = at(x - side * EDGE * bubble.depth, y, bubble.depth)
            * Affine3A::from_rotation_y(ry.to_radians())
            * Affine3A::from_rotation_x(rx.to_radians());
        map.art
            .draw(kind.piece, look * WIDTHS + key, place, camera, false);
        if extension < bubble.opening || close.is_some() {
            return;
        }
        let inset = (1. + side) * EXTRA * 0.5;
        let [mut x, y] = kind.texts[seat];
        let missing = (bubble.fewest_columns - self.width).max(0.);
        x += missing * bubble.advance * 0.5;
        if right {
            x += if missing > 0. {
                285.
            } else {
                (20. - self.width).max(0.) * 19.
            };
        }
        let shown = (elapsed - bubble.opening).div_ceil(bubble.letter) as usize;
        self.words
            .draw(shown, [x * UNIT + inset, y * UNIT], UNIT, bubble.advance * UNIT);
        if let Some((name, columns)) = &self.label {
            let [x, y] = kind.labels[seat];
            map.art
                .draw(97, look, at(x + side * EDGE * 599., y, -599.), camera, false);
            let [x, y] = kind.names[seat];
            let size = (6. / columns.max(6.)).min(1.);
            let left = x + 8. * (6. - columns * size);
            name.draw(
                usize::MAX,
                [left * UNIT + inset, y * UNIT + 5.],
                0.8 * UNIT * size,
                16. * UNIT * size,
            );
        }
    }
}
impl Map {
    pub(super) fn name(&self, game: &Game, s: &Campaign, seat: usize, figure: usize) -> Vec<TextToken> {
        if seat == 0 {
            return self.messages.write(&s.name);
        }
        let n = self.scene.speakers.get(figure).copied().unwrap_or(17);
        let speaker = game
            .library
            .commanders
            .values()
            .find(|p| p.number == Some(n as i64));
        let name = speaker.and_then(|p| p.name.in_languages(["en"])).unwrap_or("");
        self.messages.write(name)
    }
    pub(super) fn backdrop(&self, s: &Campaign, tick: u32, view: bool, gear: bool) {
        let camera = projection();
        let arrive = (1. - tick as f32 / self.scene.slide as f32).max(0.);
        if view {
            let v = &self.scene.view;
            let piece = v.places[s.place];
            let offset = EDGE * 1000. + 500. * arrive;
            self.art
                .draw(73, s.time, at(offset + 188.75, -152.5, -1000.), camera, false);
            let rise = if piece == v.high { v.rise } else { 0. };
            for (id, x, y, z) in [(85, 330., -90., -996.), (84, 75., -75., -996.)] {
                let x = (x + 30. - v.wind * tick as f32).rem_euclid(v.turn_back) - 30.;
                self.art
                    .draw(id, s.time, at(offset + x, y + rise, z), camera, false);
            }
            self.art
                .draw(piece, 0, at(offset + 200., -150., -995.), camera, false);
        }
        if gear {
            let turn = (-0.3515625 * tick as f32).to_radians();
            self.art.draw(
                72,
                0,
                at(-320. - EDGE * 1000. - 300. * arrive, -240., -1000.) * Affine3A::from_rotation_z(turn),
                camera,
                false,
            );
        }
    }

    #[cfg(all(feature = "preview", not(target_os = "vita")))]
    pub(super) fn samples(&self, game: &Game, s: &Campaign, ui: &mut Ui) -> Result<()> {
        for (seat, text) in [
            (Some(0), 0),
            (Some(1), 126),
            (Some(2), 2),
            (Some(3), 103),
            (None, 17),
        ] {
            let words = self.words(text, &s.name)?;
            ui.begin();
            self.land(game, s, 78, ui, true);
            self.backdrop(s, 78, true, true);
            self.portrait(0, 0, None, 0.);
            let name = self.name(game, s, seat.unwrap_or(0), 1);
            let line = Line::new(self, &words, seat, &name);
            line.draw(self, line.complete, None);
            screenshot(ui, &format!("dialogue-{}.ppm", seat.unwrap_or(4)))?;
            ui.finish();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widths_ignore_colour_and_measure_the_longest_line() {
        use TextToken::*;
        let words = [
            Letter(0),
            Colour(Some(3)),
            Space,
            Letter(1),
            Line,
            Letter(2),
            Line,
        ];
        assert_eq!(width(&words, 0.5), 1.5);
        assert_eq!(width(&words, 1.), 3.);
        assert_eq!(shape(12., 0.), 0);
        assert_eq!(shape(12.5, 1.), 25);
        assert_eq!(shape(25., 1.), WIDTHS - 1);
    }
}
