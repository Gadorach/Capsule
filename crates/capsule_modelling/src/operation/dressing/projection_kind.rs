use glam::Quat;

/// How the image is put on faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProjectionKind {
    /// As it is seen from a camera, which is turned so.
    View(Quat),
    /// Along the axis each face looks at the most.
    Box,
    /// The whole image on each face.
    Fill,
    /// Flat pieces side by side, cut where the angle between two faces is larger than this one, in degrees.
    Pieces(f32),
}
