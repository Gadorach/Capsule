//! Lines that show where the pictures of the layers and what is marked are.

use capsule_modelling::view::silhouette;
use capsule_render::overlay::{OverlayColour, OverlayLine};
use capsule_render::scene::{CameraView, LensShape};
use glam::{Vec2, Vec3};

use super::{SpaceLayer, SpacePiece, SpaceScreen, SpaceSight};
use crate::free_view::SELECTED_COLOUR;

/// The picture of the original, and the one of the player.
const PICTURE_COLOUR: OverlayColour = OverlayColour::opaque(250, 250, 252);
const WIDE_COLOUR: OverlayColour = OverlayColour([250, 250, 252, 110]);
/// From the camera to the corners of its picture.
const SIGHT_COLOUR: OverlayColour = OverlayColour([250, 250, 252, 70]);
/// What the mouse is over.
const POINTED_COLOUR: OverlayColour = OverlayColour([120, 200, 255, 200]);
const PICTURE_WIDTH: f32 = 2.0;
const THIN: f32 = 1.0;
const SELECTED_WIDTH: f32 = 2.0;

/// The camera of the main layer, what its picture shows and the edges around what is marked.
pub(in crate::screen) fn world_lines(space: &SpaceScreen, sight: &SpaceSight) -> Vec<OverlayLine> {
    let mut lines = Vec::new();
    if let Some(layer) = space.main_layer() {
        lines.extend(picture_lines(layer, sight.spread));
    }
    let marked = [
        (&sight.pointed, POINTED_COLOUR, THIN),
        (&sight.selected, SELECTED_COLOUR, SELECTED_WIDTH),
    ];
    for (piece, colour, width) in marked {
        if let Some((_, piece)) = piece.as_ref().and_then(|piece| space.find(piece)) {
            lines.extend(edges(piece, &sight.camera, colour, width));
        }
    }
    lines
}

fn picture_lines(layer: &SpaceLayer, spread: Vec2) -> impl Iterator<Item = OverlayLine> {
    let original = layer.corners(Vec2::ONE);
    let wide = layer.corners(spread);
    let sides = |corners: [Vec3; 4], colour, width| {
        let next = corners.into_iter().cycle().skip(1);
        let sides = corners.into_iter().zip(next);
        sides.map(move |(from, to)| OverlayLine::plain([from, to], colour, width))
    };
    let is_wider = spread != Vec2::ONE;
    let sight = layer
        .eye()
        .into_iter()
        .flat_map(move |eye| original.map(|corner| OverlayLine::plain([eye, corner], SIGHT_COLOUR, THIN)));
    let wide = sides(wide, WIDE_COLOUR, THIN).filter(move |_| is_wider);
    sides(original, PICTURE_COLOUR, PICTURE_WIDTH)
        .chain(wide)
        .chain(sight)
}

fn edges(
    piece: &SpacePiece,
    camera: &CameraView,
    colour: OverlayColour,
    width: f32,
) -> impl Iterator<Item = OverlayLine> {
    let sight = camera.view();
    let edges = silhouette(&piece.triangles, |place| {
        let place = sight.transform_point3(place);
        match camera.lens.shape {
            LensShape::Perspective { .. } => {
                (place.z < -camera.lens.near).then(|| place.truncate() / -place.z)
            }
            LensShape::Flat { .. } => Some(place.truncate()),
        }
    });
    edges
        .into_iter()
        .map(move |ends| OverlayLine::plain(ends, colour, width))
}
