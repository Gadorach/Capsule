use glam::Vec3;

/// Share of its width a unit has when it starts to grow.
const FIRST_WIDTH: f32 = 0.1;
/// Angle of the sine curve the growths follow.
const CURVE_ANGLE: f32 = std::f32::consts::FRAC_PI_2;

/// Size of a unit that has grown for a share of the time.
///
/// It starts thin and tall, `height_loss` being how many times its height it loses while its width grows from nothing.
pub(super) fn grown(share: f32, height_loss: f32) -> Vec3 {
    let width = FIRST_WIDTH + (1.0 - FIRST_WIDTH) * eased(share);
    Vec3::new(width, 1.0 + height_loss * (1.0 - width), width)
}

/// Share of the way of a growth that is slower and slower.
pub(super) fn eased(share: f32) -> f32 {
    libm::sinf(CURVE_ANGLE * share)
}
