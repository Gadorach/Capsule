use capsule_model::light::SceneLight;
use glam::Vec3;

/// Colours the lights of a layer go to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightChange {
    /// Colour of each light, in the order of their scene, the lights without any staying as they are.
    pub colours: Vec<Vec3>,
    /// How much of the way they have gone, from 0 to 1.
    pub share: f32,
}

impl LightChange {
    /// The lights once they are changed.
    #[must_use]
    pub fn apply(&self, lights: &[SceneLight]) -> Vec<SceneLight> {
        let mut changed = lights.to_vec();
        for (light, colour) in changed.iter_mut().zip(&self.colours) {
            light.colour = light.colour.lerp(*colour, self.share);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::light::LightKind;

    use super::*;

    #[test]
    fn a_light_without_a_new_colour_stays_as_it_is() {
        let white = SceneLight {
            colour: Vec3::ONE,
            kind: LightKind::Ambient,
            has_specular: false,
        };
        let change = LightChange {
            colours: vec![Vec3::ZERO],
            share: 0.25,
        };
        let changed = change.apply(&[white, white]);
        assert_eq!(changed[0].colour, Vec3::splat(0.75));
        assert_eq!(changed[1], white);
    }
}
