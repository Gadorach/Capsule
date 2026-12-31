use std::collections::BTreeMap;

use super::{PieceAnimation, SceneFile};
use crate::DecodeError;
use crate::material::{Dye, Dyeable};
use crate::model::{Model, Repaintable};
use crate::source::{Decode, SourceFile};

/// A model whose parts can have a movement of their own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MovingModel {
    /// The model.
    pub model: Model,
    /// The first movement of each part that has any, by the number of the part.
    pub movements: BTreeMap<usize, PieceAnimation>,
}

impl Decode for MovingModel {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let SceneFile { model, pieces, .. } = SceneFile::decode(file)?;
        let pieces = pieces.into_iter().enumerate();
        let movements = pieces.filter_map(|(part, piece)| Some((part, piece.animations.into_iter().next()?)));
        Ok(Self {
            model,
            movements: movements.collect(),
        })
    }
}

impl Repaintable for MovingModel {
    fn painted(&mut self) -> &mut Model {
        &mut self.model
    }
}

impl Dyeable for MovingModel {
    fn dye(&mut self, dyes: &[Dye]) {
        for movement in self.movements.values_mut() {
            movement.dye(&self.model.materials, dyes);
        }
        self.model.dye(dyes);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::animation::{Interpolation, Keyframe, Track, VectorTrack};
    use crate::material::{AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, Material};
    use crate::scene::{ColourTrack, MaterialAnimation};

    /// Red becomes blue.
    const BLUE: Dye = Dye {
        hues: [330.0, 30.0],
        least_saturation: 0.3,
        turn: 240.0,
        saturation: 1.0,
        brightness: 1.0,
    };

    fn track(first: f32, second: f32) -> Track {
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Hold,
        };
        Track {
            keys: vec![key(0.0, first), key(1.0, second)],
        }
    }

    /// Two red materials, the movement of the first part making the second one darker and lighter.
    fn moving() -> MovingModel {
        let material = Material {
            diffuse: Vec3::X,
            ambient: Vec3::ONE,
            specular: Vec3::ONE,
            alpha: 1.0,
            shininess: 1.0,
            colour_source: ColourSource::Material,
            alpha_source: ColourSource::Material,
            is_lit: true,
            has_specular: false,
            blend: BlendMode::Opaque,
            turn: DrawTurn::First,
            alpha_test: AlphaTest::default(),
            depth_test: DepthTest::default(),
            writes_depth: true,
            culling: None,
            layers: Vec::new(),
        };
        let animation = MaterialAnimation {
            material: 1,
            transparency: track(0.0, 0.25),
            diffuse: ColourTrack::from(VectorTrack {
                axes: [track(1.0, 0.5), Track::default(), Track::default()],
            }),
            ..MaterialAnimation::default()
        };
        let movement = PieceAnimation {
            materials: vec![animation],
            ..PieceAnimation::default()
        };
        MovingModel {
            model: Model {
                materials: vec![material.clone(), material],
                ..Model::default()
            },
            movements: BTreeMap::from([(0, movement)]),
        }
    }

    #[test]
    fn a_dye_changes_the_colours_of_every_frame() {
        let mut dyed = moving();
        dyed.dye(&[BLUE]);
        for (frame, brightness) in [(0.0, 1.0), (1.0, 0.5)] {
            let materials = &dyed.model.materials;
            let changed: Vec<_> = dyed.movements[&0].changed_materials(materials, frame).collect();
            let [still, changed] = [&materials[0], &changed[0].1].map(|material| material.diffuse);
            assert!(still.abs_diff_eq(Vec3::Z, 1e-5), "{still}");
            assert!(changed.abs_diff_eq(Vec3::Z * brightness, 1e-5), "{changed}");
        }
    }
}
