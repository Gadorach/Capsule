use crate::mesh::Mesh;

/// What the changes of a surface start from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceSource<'a> {
    /// The surface as the file has it, without anything when the file does not have it.
    pub mesh: &'a Mesh,
    /// Every surface of the file.
    pub meshes: &'a [Mesh],
    /// Position of the first joint of the part among those of the file.
    pub first_joint: usize,
}
