use std::collections::BTreeSet;

use glam::Vec2;

use crate::mesh::EditMesh;
use crate::mesh::element::FaceKey;
use crate::operation::OperationRefusal;

/// Moves some corners on the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveImage {
    /// Where the middle of the turn and of the scale is on the image.
    pub pivot: Vec2,
    /// How far they go.
    pub step: Vec2,
    /// How much they turn, in radians.
    pub turn: f32,
    /// How much larger they become.
    pub scale: Vec2,
}

impl Default for MoveImage {
    fn default() -> Self {
        Self {
            pivot: Vec2::ZERO,
            step: Vec2::ZERO,
            turn: 0.0,
            scale: Vec2::ONE,
        }
    }
}

impl MoveImage {
    /// Moves corners, given by their faces and their positions in them.
    ///
    /// # Errors
    /// Fails when there is no corner.
    pub fn apply(
        self,
        mesh: &mut EditMesh,
        corners: &BTreeSet<(FaceKey, usize)>,
    ) -> Result<(), OperationRefusal> {
        if corners.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let turn = Vec2::from_angle(self.turn);
        for (face, corner) in corners {
            let corner = mesh
                .faces
                .get_mut(*face)
                .and_then(|face| face.corners.get_mut(*corner));
            if let Some(corner) = corner {
                let place = (corner.coordinates - self.pivot) * self.scale;
                corner.coordinates = self.pivot + turn.rotate(place) + self.step;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn corners_turn_grow_and_move_on_the_image() {
        let (mut mesh, _) = grid(1, 1);
        let face = mesh.faces.keys().next().expect("a face");
        let moved = MoveImage {
            pivot: Vec2::ONE,
            step: Vec2::X,
            turn: FRAC_PI_2,
            scale: Vec2::splat(2.0),
        };
        moved.apply(&mut mesh, &[(face, 0)].into()).expect("a corner");
        let places: Vec<_> = mesh.faces[face]
            .corners
            .iter()
            .map(|corner| corner.coordinates)
            .collect();
        assert!(places[0].abs_diff_eq(Vec2::new(4.0, -1.0), 1e-5), "{places:?}");
        assert_eq!(places[1], Vec2::Y);
        assert!(moved.apply(&mut mesh, &BTreeSet::new()).is_err());
    }
}
