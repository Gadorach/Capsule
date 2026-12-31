use capsule_content::definition::jet::JetFlame;
use glam::{Affine3A, EulerRot, Quat};

/// Where a flame of a jet is on what carries it, before its size.
#[must_use]
pub fn flame_place(flame: &JetFlame) -> Affine3A {
    let [x, y, z] = flame.rotation.map(f32::to_radians);
    Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, x, y, z), flame.offset.into())
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::{AssetReference, PictureReference};
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_flame_turned_around_the_axis_across_goes_away_along_the_front() {
        let scene: AssetReference = toml::from_str("file = 'effects.arc'").expect("a valid reference");
        let flame = JetFlame {
            picture: PictureReference { scene, piece: 0 },
            joint: None,
            part: None,
            offset: [0.0, 0.0, -250.0],
            rotation: [90.0, 0.0, 0.0],
            bend: 0.0,
            size: 2.0,
        };
        let place = flame_place(&flame);
        assert!((place.transform_vector3(Vec3::Y) - Vec3::Z).length() < 1e-6);
        assert_eq!(Vec3::from(place.translation), Vec3::new(0.0, 0.0, -250.0));
    }
}
