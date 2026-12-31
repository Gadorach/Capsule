use capsule_model::scene::Filling;
use capsule_script::convert::number;
use glam::Vec2;
use rhai::{Array, Dynamic, ImmutableString};

const FILLING: &str = "whole, reaching, across, upwards, stretched or covering";
/// Every way to take the room.
const FILLINGS: [Filling; 6] = [
    Filling::Whole,
    Filling::Reaching,
    Filling::Across,
    Filling::Upwards,
    Filling::Stretched,
    Filling::Covering,
];
const HOLD: &str = "how far it goes with the sides of the picture, across and upwards";

/// How something takes the room around it, as the scripts write it.
pub(super) const fn filling_name(filling: Filling) -> &'static str {
    match filling {
        Filling::Whole => "whole",
        Filling::Reaching => "reaching",
        Filling::Across => "across",
        Filling::Upwards => "upwards",
        Filling::Stretched => "stretched",
        Filling::Covering => "covering",
    }
}

/// The name of every way to take the room.
pub(crate) fn filling_names() -> [&'static str; 6] {
    FILLINGS.map(filling_name)
}

/// How something takes the room around it.
pub(super) fn filling(value: &Dynamic) -> Result<Filling, &'static str> {
    let name = value.read_lock::<ImmutableString>().ok_or(FILLING)?;
    FILLINGS
        .into_iter()
        .find(|&filling| filling_name(filling) == name.as_str())
        .ok_or(FILLING)
}

/// Something across the picture then upwards, as the scripts read it.
pub(super) fn told(sides: Vec2) -> Dynamic {
    Array::from(sides.to_array().map(Dynamic::from)).into()
}

/// How far something goes with the sides of the picture.
pub(super) fn hold(value: &Dynamic) -> Result<Vec2, &'static str> {
    let shares = value.clone().try_cast::<Array>().ok_or(HOLD)?;
    let shares: Vec<f32> = shares.iter().filter_map(|share| number(share).ok()).collect();
    <[f32; 2]>::try_from(shares).map(Vec2::from).map_err(|_| HOLD)
}

/// A value that replaces the one of the layer, or nothing to follow the layer.
pub(super) fn own<T>(
    value: &Dynamic,
    read: impl Fn(&Dynamic) -> Result<T, &'static str>,
) -> Result<Option<T>, &'static str> {
    if value.is_unit() {
        Ok(None)
    } else {
        read(value).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_read_as_they_are_written() {
        for wanted in FILLINGS {
            assert_eq!(filling(&filling_name(wanted).into()), Ok(wanted));
        }
        assert_eq!(filling(&"wide".into()), Err(FILLING));
        assert_eq!(filling(&Dynamic::from(1.0_f32)), Err(FILLING));
    }

    #[test]
    fn a_hold_has_two_numbers() {
        let side = Vec2::new(-1.0, 0.5);
        assert_eq!(hold(&told(side)), Ok(side));
        assert_eq!(hold(&Array::new().into()), Err(HOLD));
        assert_eq!(own(&Dynamic::UNIT, hold), Ok(None));
    }
}
