use std::sync::Arc;

use capsule_content::definition::LetterColour;
use capsule_model::scene::Fitting;
use capsule_model::text::letter_material;
use capsule_screen::board::{Shared, Text, TextStance};

use super::piece_moment::{PieceMoment, Trace};
use crate::screen::ScreenModels;

/// Position of the only material of the letters.
const LETTER_MATERIAL: usize = 0;
/// Colour of the letters whose own colour the palette lacks.
const PLAIN: LetterColour = LetterColour {
    inside: [1.0; 3],
    outline: [0.0; 3],
};

/// The letters of a text now, as the pieces of a scene, if it is shown and stands in some way.
pub(super) fn letter_moments(
    shared: &Shared<Text>,
    stands: impl Fn(TextStance) -> bool,
    palette: &[LetterColour],
    models: &ScreenModels,
    layer: Fitting,
) -> Vec<PieceMoment> {
    let text = shared.lock();
    if !text.is_visible || !stands(text.stance) {
        return Vec::new();
    }
    let model = models.get(&text.source, &text.file.scene);
    let letters = text.letters().enumerate().map(|(position, letter)| {
        let colour = palette.get(letter.colour).unwrap_or(&PLAIN);
        let mut material = letter_material(colour.inside.into(), colour.outline.into());
        material.alpha *= text.opacity;
        PieceMoment {
            key: (shared.address(), position),
            model: Arc::clone(&model),
            first_joint: letter.letter,
            skeleton: None,
            first_in_skeleton: 0,
            joints: vec![text.transform(letter.place)],
            visible_joints: vec![true],
            materials: vec![(LETTER_MATERIAL, material)],
            vertices: Vec::new(),
            fitting: text.fitting.within(layer),
            only_light: None,
            trace: Trace::default(),
        }
    });
    letters.collect()
}
