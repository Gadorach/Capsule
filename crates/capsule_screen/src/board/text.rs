use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use capsule_model::text::{LETTER_SIZE, TextFile, TextToken};
use glam::{Affine3A, Quat, Vec2, Vec3};

use super::{ModelSource, OwnFitting, TextStance};

/// Share of the width of a letter that a half space leaves.
const HALF: f32 = 0.5;
/// Distance between two letters, unless the script chooses it.
const USUAL_ADVANCE: f32 = 22.0;

/// A text written in a layer.
#[derive(Debug, Clone)]
pub struct Text {
    /// Where the letters come from.
    pub source: ModelSource,
    /// Content of that file.
    pub file: Arc<TextFile>,
    /// What is written.
    pub tokens: Vec<TextToken>,
    /// Whether the text is drawn.
    pub is_visible: bool,
    /// How it stands in the layer.
    pub stance: TextStance,
    /// What the places of a text among the actors are counted from.
    pub frame: Affine3A,
    /// Place of the first letter, in the units of a flat layer for a text over the actors.
    pub place: Vec3,
    /// What the size of the letters is multiplied by.
    pub size: f32,
    /// Distance between two letters of the usual width.
    pub advance: f32,
    /// Share of that distance the letters take.
    pub letter_width: f32,
    /// Position of the usual colour in the palette of the screen.
    pub colour: usize,
    /// Opacity of the text.
    pub opacity: f32,
    /// Number of letters shown, the spaces not counting, or nothing to show them all.
    pub shown: Option<usize>,
    /// Number of letters it counts for while they appear one after the other, or nothing for its own number.
    pub counted: Option<usize>,
    /// Where it goes on a picture of another shape, unless it is as the rest of the layer.
    pub fitting: OwnFitting,
}

/// A letter of a text, where it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedLetter {
    /// Position of the letter in its file.
    pub letter: usize,
    /// Its place, counted like the one of its text.
    pub place: Vec3,
    /// Position of its colour in the palette of the screen.
    pub colour: usize,
}

impl Text {
    /// A text in the upper left corner.
    #[must_use]
    pub const fn new(source: ModelSource, file: Arc<TextFile>, tokens: Vec<TextToken>) -> Self {
        Self {
            source,
            file,
            tokens,
            is_visible: true,
            stance: TextStance::Flat,
            frame: Affine3A::IDENTITY,
            place: Vec3::ZERO,
            size: 1.0,
            advance: USUAL_ADVANCE,
            letter_width: 1.0,
            colour: 0,
            opacity: 1.0,
            shown: None,
            counted: None,
            fitting: OwnFitting::AS_ITS_LAYER,
        }
    }

    /// Number of letters it counts for, the spaces not counting.
    #[must_use]
    pub fn length(&self) -> usize {
        self.counted.unwrap_or_else(|| self.letter_count())
    }

    fn letter_count(&self) -> usize {
        let is_letter = |token: &&TextToken| matches!(token, TextToken::Letter(_));
        self.tokens.iter().filter(is_letter).count()
    }

    /// Number of lines.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.tokens.split(|&token| token == TextToken::Line).count()
    }

    /// Number of letters and spaces of the longest line.
    #[must_use]
    pub fn column_count(&self) -> usize {
        let columns = |line: &[TextToken]| {
            let is_column = |token: &&TextToken| {
                matches!(
                    token,
                    TextToken::Letter(_) | TextToken::Space | TextToken::HalfSpace
                )
            };
            line.iter().filter(is_column).count()
        };
        let lines = self.tokens.split(|&token| token == TextToken::Line);
        lines.map(columns).max().unwrap_or_default()
    }

    /// Width of the longest line, in letters of the usual width.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.column_count() as f32 * self.letter_width
    }

    /// Whether every letter is shown.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.shown.is_none_or(|shown| shown >= self.length())
    }

    /// What brings a letter to its place, its own upper left corner being the origin.
    #[must_use]
    pub fn transform(&self, place: Vec3) -> Affine3A {
        let turn = match self.stance {
            TextStance::Flat => {
                return Affine3A::from_scale_rotation_translation(
                    Vec3::splat(self.size),
                    Quat::IDENTITY,
                    place,
                );
            }
            TextStance::Upright => Quat::IDENTITY,
            TextStance::Lying => Quat::from_rotation_x(-FRAC_PI_2),
        };
        let middle = Vec3::new(-LETTER_SIZE, LETTER_SIZE, 0.0) * HALF;
        self.frame
            * Affine3A::from_scale_rotation_translation(Vec3::splat(self.size), turn, place)
            * Affine3A::from_translation(middle)
    }

    /// The letters shown, where they are drawn.
    pub fn letters(&self) -> impl Iterator<Item = PlacedLetter> {
        let mut pen = Vec2::ZERO;
        let mut colour = self.colour;
        let step = self.advance * self.letter_width;
        let placed = self.tokens.iter().filter_map(move |token| {
            match *token {
                TextToken::Letter(letter) => {
                    let place = self.place + Vec3::new(pen.x, -pen.y, 0.0);
                    pen.x += step;
                    return Some(PlacedLetter {
                        letter,
                        place,
                        colour,
                    });
                }
                TextToken::Space => pen.x += step,
                TextToken::HalfSpace => pen.x += step * HALF,
                TextToken::Line => pen = Vec2::new(0.0, pen.y + LETTER_SIZE * self.size),
                TextToken::Colour(change) => colour = change.unwrap_or(self.colour),
                TextToken::Variable(_) => {}
            }
            None
        });
        placed.take(self.shown_letters())
    }

    /// Number of its own letters that are shown.
    fn shown_letters(&self) -> usize {
        match (self.shown, self.counted) {
            (None, _) => usize::MAX,
            (Some(shown), None) => shown,
            (Some(shown), Some(counted)) => {
                let shown = shown.min(counted) * self.letter_count();
                shown.div_ceil(counted.max(1))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;

    use super::*;

    fn text(tokens: Vec<TextToken>) -> Text {
        let asset = AssetReference::whole("story.mdt".to_owned().try_into().expect("a valid name"));
        Text::new(asset.into(), Arc::default(), tokens)
    }

    #[test]
    fn texts_that_count_for_the_same_length_are_written_in_the_same_time() {
        let shown = |own: usize, shown| {
            let text = Text {
                shown: Some(shown),
                counted: Some(4),
                ..text(vec![TextToken::Letter(1); own])
            };
            (text.letters().count(), text.is_complete())
        };
        assert_eq!(
            [0, 1, 3, 4].map(|step| shown(8, step)),
            [(0, false), (2, false), (6, false), (8, true)]
        );
        assert_eq!(
            [0, 1, 3, 9].map(|step| shown(2, step)),
            [(0, false), (1, false), (2, false), (2, true)]
        );
        assert_eq!(shown(0, 3), (0, false));
    }

    #[test]
    fn letters_follow_each_other() {
        let written = Text {
            place: Vec3::new(10.0, -20.0, 0.0),
            shown: Some(2),
            ..text(vec![
                TextToken::Letter(4),
                TextToken::Line,
                TextToken::Space,
                TextToken::Colour(Some(3)),
                TextToken::Letter(5),
                TextToken::Letter(6),
            ])
        };
        let letters: Vec<_> = written.letters().collect();
        assert_eq!(letters.len(), 2);
        assert_eq!(letters[0].place, written.place);
        assert_eq!(letters[1].place, Vec3::new(32.0, -44.0, 0.0));
        assert_eq!((letters[0].colour, letters[1].colour), (0, 3));
        assert!(!written.is_complete());
        assert_eq!((written.line_count(), written.column_count()), (2, 3));
    }

    #[test]
    fn letters_among_the_actors_are_centred() {
        let mut written = Text {
            stance: TextStance::Upright,
            frame: Affine3A::from_translation(Vec3::X),
            size: 0.5,
            ..text(Vec::new())
        };
        let corner = |text: &Text| text.transform(Vec3::Z).transform_point3(Vec3::ZERO);
        assert_eq!(corner(&written), Vec3::new(-5.0, 6.0, 1.0));
        written.stance = TextStance::Lying;
        assert!(corner(&written).abs_diff_eq(Vec3::new(-5.0, 0.0, -5.0), 1e-5));
    }

    #[test]
    fn narrow_letters_are_closer() {
        let written = Text {
            letter_width: 0.5,
            advance: 20.0,
            ..text(vec![
                TextToken::Letter(1),
                TextToken::Space,
                TextToken::HalfSpace,
                TextToken::Letter(2),
            ])
        };
        let last = written.letters().last().expect("a letter");
        assert_eq!(last.place.x, 25.0);
        assert_eq!((written.column_count(), written.width()), (4, 2.0));
    }
}
