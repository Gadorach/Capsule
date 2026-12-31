use capsule_model::mesh::Vertex;
use capsule_model::scene::{PiecePose, SceneFile, ScenePiece};
use capsule_screen::board::Widening;
use glam::{Mat4, Vec3Swizzles as _};

/// Vertices of the meshes of a piece that takes more room, `changed` being those its movement has replaced.
pub(super) fn widened_vertices(
    widening: &Widening,
    scene: &SceneFile,
    piece: &ScenePiece,
    pose: &PiecePose,
    changed: Vec<(usize, Vec<Vertex>)>,
) -> Vec<(usize, Vec<Vertex>)> {
    let Some(middle) = pose.joints.first().map(|root| root.translation) else {
        return changed;
    };
    let skins: Vec<_> = piece.skeleton.skin(&pose.joints).collect();
    let widened = |vertex: &Vertex| {
        let joints = vertex.joints.iter().zip(vertex.weights);
        let moves = joints.filter_map(|(&joint, weight)| {
            let joint = usize::from(joint).checked_sub(piece.first_joint)?;
            Some(Mat4::from(skins.get(joint)?.skin) * weight)
        });
        let placed = moves.fold(Mat4::ZERO, |sum, joint| sum + joint);
        let place = placed.transform_point3(vertex.position);
        let shift = widening.shift(place.xy() - middle.truncate());
        Vertex {
            position: placed.inverse().transform_point3(place + shift.extend(0.0)),
            ..*vertex
        }
    };
    let joints = piece.first_joint..piece.first_joint + skins.len();
    let meshes = scene.model.meshes.iter().enumerate();
    let meshes = meshes.filter(|(_, mesh)| joints.contains(&mesh.joint));
    let meshes = meshes.map(|(position, mesh)| {
        let own = changed.iter().find(|(other, _)| *other == position);
        let vertices = own.map_or(&mesh.vertices, |(_, vertices)| vertices);
        (position, vertices.iter().map(widened).collect())
    });
    meshes.collect()
}
