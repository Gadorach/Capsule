use super::MeshWork;

/// What the player works on.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum EditMode {
    /// The joints and the surfaces, as a whole.
    #[default]
    Objects,
    /// The geometry of a part.
    Mesh(MeshWork),
}
