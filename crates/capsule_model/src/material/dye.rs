use glam::Vec3;
use palette::{FromColor, Hsv, RgbHue, ShiftHueAssign, Srgb};

use super::Dyeable;
use crate::model::Model;

/// Bytes of a pixel: red, green, blue, then alpha.
const PIXEL: usize = 4;

/// A change of some colours of a model into others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dye {
    /// First and last hue it changes, in degrees, through 0 when the last one is the lower.
    pub hues: [f32; 2],
    /// Saturation from which a colour changes, from 0 to 1.
    pub least_saturation: f32,
    /// Degrees added to the hue.
    pub turn: f32,
    /// Multiplies the saturation.
    pub saturation: f32,
    /// Multiplies the brightness.
    pub brightness: f32,
}

impl Dye {
    /// The colour once changed, or nothing when it is not one of those that change.
    fn change(&self, colour: Vec3) -> Option<Vec3> {
        let mut colour = Hsv::from_color(Srgb::from(colour.to_array()));
        let [first, last] = self
            .hues
            .map(|hue| RgbHue::from_degrees(hue).into_positive_degrees());
        let hue = colour.hue.into_positive_degrees();
        let is_between = if first <= last {
            (first..=last).contains(&hue)
        } else {
            hue >= first || hue <= last
        };
        if !is_between || colour.saturation < self.least_saturation {
            return None;
        }
        colour.shift_hue_assign(self.turn);
        colour.saturation = (colour.saturation * self.saturation).min(1.0);
        colour.value = (colour.value * self.brightness).min(1.0);
        Some(Vec3::from_array(Srgb::from_color(colour).into()))
    }

    /// A colour once changed by the first dye it takes.
    pub(crate) fn first_of(dyes: &[Self], colour: Vec3) -> Vec3 {
        dyes.iter().find_map(|dye| dye.change(colour)).unwrap_or(colour)
    }
}

impl Dyeable for Model {
    fn dye(&mut self, dyes: &[Dye]) {
        for texture in &mut self.textures {
            for pixel in texture.pixels.as_chunks_mut::<PIXEL>().0 {
                let [red, green, blue, _] = *pixel;
                let colour = Srgb::new(red, green, blue).into_format::<f32>();
                let colour = Dye::first_of(dyes, Vec3::from_array(colour.into()));
                let colour: [u8; 3] = Srgb::from(colour.to_array()).into_format::<u8>().into();
                pixel[..colour.len()].copy_from_slice(&colour);
            }
        }
        for material in &mut self.materials {
            for colour in [
                &mut material.diffuse,
                &mut material.ambient,
                &mut material.specular,
            ] {
                *colour = Dye::first_of(dyes, *colour);
            }
            let recolourings = material.layers.iter_mut();
            for recolouring in recolourings.filter_map(|layer| layer.recolouring.as_mut()) {
                recolouring.constant = Dye::first_of(dyes, recolouring.constant);
                recolouring.registers = recolouring.registers.map(|colour| Dye::first_of(dyes, colour));
            }
        }
        for vertex in self.meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
            vertex.colour = Dye::first_of(dyes, vertex.colour.truncate()).extend(vertex.colour.w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::TextureImage;

    /// Red becomes blue.
    const BLUE: Dye = Dye {
        hues: [330.0, 30.0],
        least_saturation: 0.3,
        turn: 240.0,
        saturation: 1.0,
        brightness: 1.0,
    };
    /// Blue becomes green.
    const GREEN: Dye = Dye {
        hues: [200.0, 260.0],
        turn: -120.0,
        ..BLUE
    };

    #[test]
    fn a_dye_only_changes_its_own_hues() {
        assert!(Dye::first_of(&[BLUE], Vec3::X).abs_diff_eq(Vec3::Z, 1e-5));
        assert_eq!(Dye::first_of(&[BLUE], Vec3::Y), Vec3::Y);
        let grey = Vec3::new(0.5, 0.45, 0.45);
        assert_eq!(Dye::first_of(&[BLUE], grey), grey);
    }

    #[test]
    fn a_colour_takes_only_one_dye() {
        assert!(Dye::first_of(&[BLUE, GREEN], Vec3::X).abs_diff_eq(Vec3::Z, 1e-5));
        assert!(Dye::first_of(&[BLUE, GREEN], Vec3::Z).abs_diff_eq(Vec3::Y, 1e-5));
    }

    #[test]
    fn the_pictures_of_a_model_keep_their_opacity() {
        let mut model = Model {
            textures: vec![TextureImage::new(2, 1, vec![255, 0, 0, 7, 10, 200, 10, 8])],
            ..Model::default()
        };
        model.dye(&[BLUE]);
        assert_eq!(model.textures[0].pixels, [0, 0, 255, 7, 10, 200, 10, 8]);
    }
}
