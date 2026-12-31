use capsule_modelling::transform::TransformStep;
use capsule_modelling::view::Bounds;
use glam::{Vec2, Vec3};

use crate::screen::{SpaceLayer, SpacePiece};

/// Largest side of what is given another size, as a share of the picture.
const SIDE: f32 = 0.5;
/// Least and greatest sides of what the player sees well, as shares of the picture.
const SEEN_SIDES: std::ops::RangeInclusive<f32> = 0.03..=1.1;
/// How far from the middle of the picture the middle of what the player sees well can be.
const SEEN_REACH: f32 = 0.48;

/// What brings pieces that have just come together to the middle of what their layer shows, with a size that can be
/// seen, or nothing when the player already sees them well where they are.
pub fn arrival(layer: &SpaceLayer, pieces: &[&SpacePiece]) -> Option<TransformStep> {
    let boxes = pieces.iter().map(|piece| piece.bounds());
    let bounds = Bounds::of(boxes.flat_map(|bounds| [bounds.minimum, bounds.maximum]))?;
    let [corner, across, _, down] = layer.corners(Vec2::ONE);
    let middle = across.midpoint(down);
    let sides = [across - corner, corner - down];
    let ahead = layer.ahead();
    // Where the picture shows a place, from its middle and as shares of its sides, unless it is behind the camera.
    let seen = |place: Vec3| {
        let on_picture = match layer.eye() {
            None => place,
            Some(eye) => {
                let way = place - eye;
                let depth = way.dot(ahead);
                let reach = (middle - eye).dot(ahead) / depth;
                (depth > 0.0).then_some(eye + way * reach)?
            }
        };
        let way = on_picture - middle;
        Some(Vec2::from(
            sides.map(|side| way.dot(side) / side.length_squared()),
        ))
    };
    let corners = bounds.corners().map(seen);
    let is_ahead = corners.iter().all(Option::is_some);
    let shown = corners.into_iter().flatten();
    let least = shown.clone().fold(Vec2::INFINITY, Vec2::min);
    let greatest = shown.fold(Vec2::NEG_INFINITY, Vec2::max);
    let is_fit = is_ahead && SEEN_SIDES.contains(&(greatest - least).max_element());
    let reach = least.midpoint(greatest).abs().max_element();
    if is_fit && reach <= SEEN_REACH {
        return None;
    }
    // In the plane of the picture, things are as large as their box seen from the front.
    let size = bounds.maximum - bounds.minimum;
    let [width, height] = sides.map(|side| size.dot(side.normalize_or_zero().abs()) / side.length());
    let side = width.max(height);
    let keeps_size = side <= 0.0 || (is_fit && layer.eye().is_none());
    Some(TransformStep {
        pivot: bounds.centre(),
        translation: middle - bounds.centre(),
        scale: Vec3::splat(if keeps_size { 1.0 } else { SIDE / side }),
        ..TransformStep::default()
    })
}
