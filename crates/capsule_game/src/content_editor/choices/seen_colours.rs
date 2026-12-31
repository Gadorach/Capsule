use std::iter;
use std::rc::Rc;

use capsule_content::definition::form::SeenPiece;
use capsule_model::scene::SceneFile;
use capsule_modelling::movement::KeyProperty;
use glam::Vec3;
use toml::Value;

use super::Choice;
use crate::model_editor::{HeldKeys, ModelPlace};

/// The colours that a piece of a model has at some moments.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenColours {
    /// The piece.
    pub piece: SeenPiece,
    /// What has them.
    pub property: KeyProperty,
    /// Red, green and blue of the colour at each moment, up to 1.
    pub colours: Vec<[f32; 3]>,
}

impl SeenColours {
    /// Reads the colour of the piece that changes the most from one moment to another, if one does.
    pub fn of(scene: &SceneFile, piece: &SeenPiece) -> Option<Self> {
        let movement = scene.pieces.get(piece.piece)?.animations.first()?;
        let mut strongest = None;
        let mut greatest = 0.0;
        for animation in &movement.materials {
            let Some(rest) = scene.model.materials.get(animation.material) else {
                continue;
            };
            for property in animation.properties().filter(|property| property.is_colour()) {
                let moments = piece.moments.iter();
                let colours: Vec<_> = moments
                    .map(|moment| animation.numbers(property, *moment, rest))
                    .collect();
                let change = change_of(&colours);
                if change > greatest {
                    greatest = change;
                    let material = animation.material;
                    strongest = Some(Self {
                        piece: piece.clone(),
                        property: KeyProperty::Material { material, property },
                        colours,
                    });
                }
            }
        }
        strongest
    }

    /// The choices, each number having its colour.
    pub fn paint(&self, choices: &[Choice]) -> Rc<[Choice]> {
        let painted = choices.iter().map(|choice| {
            let colour = self.colour(&choice.value);
            Choice {
                colour: colour.or(choice.colour),
                ..choice.clone()
            }
        });
        painted.collect()
    }

    /// The colour that a number has.
    pub fn colour(&self, number: &Value) -> Option<[f32; 3]> {
        self.colours.get(position(number)?).copied()
    }

    /// The keys that give a number its colour, for the editor of the models.
    pub fn place(&self, number: &Value) -> Option<ModelPlace> {
        let moment = *self.piece.moments.get(position(number)?)?;
        let keys = HeldKeys {
            part: self.piece.piece,
            property: self.property,
            frames: [moment, moment + self.piece.span],
        };
        Some(ModelPlace::held(&self.piece.model, keys))
    }
}

fn position(number: &Value) -> Option<usize> {
    usize::try_from(number.as_integer()?).ok()
}

/// How much colours change from each one to the next.
fn change_of(colours: &[[f32; 3]]) -> f32 {
    let steps = iter::zip(colours, colours.iter().skip(1));
    steps
        .map(|(before, after)| Vec3::from(*before).distance(Vec3::from(*after)))
        .sum()
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;
    use capsule_model::animation::{Interpolation, Keyframe, Track, VectorTrack};
    use capsule_model::material::Material;
    use capsule_model::scene::{MaterialAnimation, MaterialProperty, PieceAnimation, ScenePiece};

    use super::*;

    fn steps(values: [f32; 2]) -> Track {
        let keys = [0.0, 2.0].into_iter().zip(values);
        Track {
            keys: keys
                .map(|(frame, value)| Keyframe {
                    frame,
                    value,
                    arriving: 0.0,
                    leaving: 0.0,
                    interpolation: Interpolation::Hold,
                })
                .collect(),
        }
    }

    /// A piece whose first material turns from white to blue while the second one hardly changes.
    fn scene() -> SceneFile {
        let colours = [
            [[1.0, 0.0], [1.0, 0.25], [1.0, 1.0]],
            [[0.5, 0.5], [0.5, 0.6], [0.5, 0.5]],
        ];
        let materials = colours.into_iter().enumerate();
        let materials = materials.map(|(material, tracks)| MaterialAnimation {
            material,
            diffuse: VectorTrack {
                axes: tracks.map(steps),
            }
            .into(),
            ..MaterialAnimation::default()
        });
        let mut scene = SceneFile {
            pieces: vec![ScenePiece {
                animations: vec![PieceAnimation {
                    length: 2.0,
                    materials: materials.collect(),
                    ..PieceAnimation::default()
                }],
                ..ScenePiece::default()
            }],
            ..SceneFile::default()
        };
        scene.model.materials = vec![Material::default(); 2];
        scene
    }

    fn seen(piece: usize, moments: &[f32]) -> SeenPiece {
        let file = "land.arc".to_owned().try_into().expect("a name");
        SeenPiece {
            name: "ground".to_owned(),
            model: AssetReference::whole(file),
            piece,
            moments: moments.to_vec(),
            span: 1.0,
        }
    }

    fn choice(value: i64) -> Choice {
        Choice {
            value: Value::Integer(value),
            label: String::new(),
            said: None,
            colour: None,
            names: None,
        }
    }

    #[test]
    fn the_colour_that_changes_the_most_is_the_one_of_the_choices() {
        let colours = SeenColours::of(&scene(), &seen(0, &[0.0, 2.0])).expect("colours");
        let property = KeyProperty::Material {
            material: 0,
            property: MaterialProperty::Diffuse,
        };
        assert_eq!(colours.property, property);
        let painted = colours.paint(&[choice(1), choice(0), choice(2), choice(-1)]);
        let painted: Vec<_> = painted.iter().map(|choice| choice.colour).collect();
        assert_eq!(painted, [Some([0.0, 0.25, 1.0]), Some([1.0; 3]), None, None]);
        let keys = colours.place(&Value::Integer(1)).and_then(|place| place.keys);
        let keys = keys.expect("the keys of the second colour");
        assert_eq!((keys.part, keys.property, keys.frames), (0, property, [2.0, 3.0]));
        assert_eq!(colours.place(&Value::Integer(2)), None);
    }

    #[test]
    fn a_piece_that_keeps_its_colours_tells_nothing() {
        assert_eq!(SeenColours::of(&scene(), &seen(0, &[0.0, 1.0])), None);
        assert_eq!(SeenColours::of(&scene(), &seen(1, &[0.0, 2.0])), None);
    }
}
