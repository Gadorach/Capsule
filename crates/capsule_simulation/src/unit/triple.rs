use capsule_script::convert::number;
use glam::Vec3;
use rhai::Dynamic;

const SIZES: &str = "a number, or a list of three numbers";
const TRIPLE: &str = "a list of three numbers";

/// The numbers a script gives along the three axes.
pub(super) fn triple(value: &Dynamic) -> Result<Vec3, &'static str> {
    let values = value.as_array_ref().map_err(|_| TRIPLE)?;
    let [x, y, z] = values.as_slice() else {
        return Err(TRIPLE);
    };
    Ok(Vec3::new(number(x)?, number(y)?, number(z)?))
}

/// The same number for the three axes, or one for each.
pub(super) fn sizes(value: &Dynamic) -> Result<Vec3, &'static str> {
    number(value)
        .map(Vec3::splat)
        .or_else(|_| triple(value))
        .map_err(|_| SIZES)
}

/// A size as the scripts see it: one number when it is the same along the three axes.
pub(super) fn size(value: Vec3) -> Dynamic {
    if value == Vec3::splat(value.x) {
        value.x.into()
    } else {
        list(value)
    }
}

/// The numbers along the three axes as the scripts see them.
pub(super) fn list(value: Vec3) -> Dynamic {
    Dynamic::from_array(value.to_array().map(Dynamic::from).to_vec())
}
