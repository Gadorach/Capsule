use capsule_model::mesh::FaceCulling;

/// A piece of the stage a camera sees through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VeiledPiece {
    /// Position of the piece in the scene of the stage.
    pub piece: usize,
    /// Whether the camera is inside it.
    pub is_around_the_eye: bool,
}

impl VeiledPiece {
    /// The side left out, so that its shape darkens what is behind it only once.
    pub const fn culling(self) -> FaceCulling {
        if self.is_around_the_eye {
            FaceCulling::Front
        } else {
            FaceCulling::Back
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_side_that_faces_the_camera_is_shown() {
        let piece = |is_around_the_eye| VeiledPiece {
            piece: 0,
            is_around_the_eye,
        };
        assert_eq!(piece(false).culling(), FaceCulling::Back);
        assert_eq!(piece(true).culling(), FaceCulling::Front);
    }
}
