//! How loud a file is unless its definition tells it.

/// The volume of a file played as it is.
const FULL_VOLUME: f32 = 1.0;

pub(super) const fn full_volume() -> f32 {
    FULL_VOLUME
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
pub(super) fn is_full_volume(volume: &f32) -> bool {
    (volume - FULL_VOLUME).abs() < f32::EPSILON
}
