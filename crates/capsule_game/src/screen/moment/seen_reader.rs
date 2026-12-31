use capsule_render::scene::PictureView;
use capsule_screen::board::ScreenBoard;
use capsule_screen::board::added::ShownLayer;
use glam::{Affine3A, Mat2, Vec3};

use super::read_actor::{ReadActor, read_actors};
use super::{PieceGrip, Reading, SeenPiece, flat_view, seen_from};
use crate::screen::LayerSpace;

/// The pieces a screen shows on a picture of some shape, from the first one drawn to the last one.
pub fn seen_pieces(board: &ScreenBoard, reading: Reading, aspect_ratio: f32) -> Vec<SeenPiece> {
    let layers = board.shown_layers();
    layers
        .iter()
        .flat_map(|layer| layer_pieces(layer, reading, aspect_ratio))
        .collect()
}

fn layer_pieces(shown: &ShownLayer, reading: Reading, aspect_ratio: f32) -> Vec<SeenPiece> {
    let layer = shown.layer.lock();
    if !layer.is_visible {
        return Vec::new();
    }
    let moment = layer.camera.moment();
    let space = LayerSpace::new([moment.as_ref(); 2], [layer.part; 2], None);
    let camera = moment.as_ref().map_or_else(|| flat_view(layer.part), seen_from);
    let view = Affine3A::from_mat4(camera.view());
    let picture = PictureView::new(&camera, layer.part, layer.is_alone, aspect_ratio);
    let actors = read_actors(&shown.actors(&layer.actors), reading, &view, &layer);
    let pieces = actors.into_iter().filter_map(|read| {
        let triangles = read.triangles(|place, fitting| picture.place(place, fitting));
        let is_shown = read.is_opaque() && !triangles.is_empty();
        is_shown.then(|| SeenPiece {
            strides: strides(&read, &picture, &view),
            grip: PieceGrip::new(read.root(), read.fitting(), space, &camera, &picture),
            piece: read.piece,
            triangles,
        })
    });
    pieces.collect()
}

/// What the place of a piece changes by when it goes across the whole picture, then down the whole picture, always at
/// the same distance of the camera.
fn strides(read: &ReadActor, picture: &PictureView, view: &Affine3A) -> [Vec3; 2] {
    let axes = view.inverse().matrix3;
    let [right, up] = [axes.x_axis, axes.y_axis].map(Vec3::from);
    let root = Vec3::from(read.root().translation);
    let place = |place| picture.place(place, read.fitting()).unwrap_or_default();
    let steps = Mat2::from_cols(place(root + right) - place(root), place(root + up) - place(root));
    if steps.determinant() == 0.0 {
        return [Vec3::ZERO; 2];
    }
    let shares = steps.inverse();
    [shares.x_axis, shares.y_axis].map(|share| right * share.x + up * share.y)
}
