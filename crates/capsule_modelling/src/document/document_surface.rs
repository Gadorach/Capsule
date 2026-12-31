use capsule_model::mesh::FaceCulling;

/// A surface of a model, made of a single material.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentSurface {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// The part it belongs to.
    pub part: usize,
    /// The joint that carries it, by its position in the part.
    pub joint: usize,
    /// Its material.
    pub material: usize,
    /// Which side of its triangles is not drawn.
    pub culling: FaceCulling,
    /// Whether it has been taken away.
    pub is_removed: bool,
}
