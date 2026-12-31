use capsule_model::scene::PiecePose;
use capsule_screen::board::Actor;
use capsule_simulation::battle::ShownBorg;
use glam::Affine3A;

use crate::battle::{FigurePiece, PosedFigure, visible_parts};

/// The body of a borg and what it holds twice, `pose` being the one of its actor and `turn` what has turned the whole
/// actor to the camera since then.
pub(super) fn borg_pieces(
    actor: &Actor,
    borg: &ShownBorg,
    pose: PiecePose,
    turn: Affine3A,
    view: &Affine3A,
) -> Vec<FigurePiece> {
    let model = &actor.scene.model;
    let shown = borg.pose();
    let mut placed = borg.placed(turn * actor.place_of_model());
    for &held in &shown.facing_parts {
        placed.face_camera(&model.skeleton, held, view);
    }
    let figure = PosedFigure {
        model,
        movements: borg.movements(),
        pose: &placed,
        visible_parts: &visible_parts(model.part_count, &shown.held_parts),
        surfaces: borg.surfaces(),
        veiled_parts: &shown.veiled_parts,
        opacity: borg.unit().state().opacity,
    };
    let mut pieces: Vec<_> = figure.pieces().collect();
    // The actor can leave out some joints of the body.
    if let Some(body) = pieces.first_mut() {
        body.visible_joints = pose.visible;
    }
    pieces
}
