use capsule_model::skeleton::Joint;

/// A joint of a part.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentJoint {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// Its place at rest, its parent being given by its position in the part.
    pub joint: Joint,
    /// Whether it shows nothing unless a movement shows it.
    pub is_hidden: bool,
    /// Whether it always faces the camera.
    pub faces_camera: bool,
    /// Whether it has been taken away.
    pub is_removed: bool,
}
