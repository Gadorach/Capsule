use capsule_model::material::{Material, TextureLayer};
use glam::Vec3;

/// Largest difference between two colours that are the same one, which the formats round.
pub(super) const SAME_COLOUR: f32 = 0.01;
/// Largest difference between two places of an image that are the same one.
const SAME_PLACEMENT: f32 = 1.0e-4;

/// The material of a file that tells all of it, with the numbers of `own` wherever the file has only rounded them.
pub(super) fn unrounded(coming: &Material, own: &Material) -> Material {
    let layers = coming.layers.iter().enumerate();
    let layers = layers.map(|(position, layer)| match own.layers.get(position) {
        Some(own) => unrounded_layer(layer, own),
        None => layer.clone(),
    });
    Material {
        diffuse: unrounded_colour(coming.diffuse, own.diffuse),
        ambient: unrounded_colour(coming.ambient, own.ambient),
        specular: unrounded_colour(coming.specular, own.specular),
        layers: layers.collect(),
        ..coming.clone()
    }
}

fn unrounded_layer(coming: &TextureLayer, own: &TextureLayer) -> TextureLayer {
    let mut layer = coming.clone();
    if layer.placement.abs_diff_eq(own.placement, SAME_PLACEMENT) {
        layer.placement = own.placement;
    }
    if let Some((colours, own)) = layer.recolouring.as_mut().zip(own.recolouring.as_ref()) {
        colours.constant = unrounded_colour(colours.constant, own.constant);
        for (register, own) in colours.registers.iter_mut().zip(own.registers) {
            *register = unrounded_colour(*register, own);
        }
    }
    layer
}

fn unrounded_colour(coming: Vec3, own: Vec3) -> Vec3 {
    if coming.abs_diff_eq(own, SAME_COLOUR) {
        own
    } else {
        coming
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine2, Vec2};

    use super::*;

    #[test]
    fn what_is_rounded_is_exact_again_and_the_rest_is_the_one_of_the_file() {
        let place = |x: f32| TextureLayer {
            placement: Affine2::from_translation(Vec2::splat(x)),
            ..TextureLayer::showing(0)
        };
        let own = Material {
            diffuse: Vec3::splat(0.5),
            specular: Vec3::splat(0.2),
            layers: vec![place(0.25)],
            ..Material::default()
        };
        let coming = Material {
            diffuse: Vec3::splat(0.502),
            specular: Vec3::splat(0.4),
            alpha: 0.3,
            layers: vec![place(0.250_01), place(0.75)],
            ..Material::default()
        };
        let expected = Material {
            diffuse: own.diffuse,
            layers: vec![place(0.25), place(0.75)],
            ..coming.clone()
        };
        assert_eq!(unrounded(&coming, &own), expected);
    }
}
