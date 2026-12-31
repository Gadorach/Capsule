use capsule_model::mesh::FaceCulling;

/// How much of a piece hides what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PieceVeil {
    /// It is as it is in its scene.
    #[default]
    Nothing,
    /// What is behind it is seen through it, this share of it being left.
    SeenThrough(f32),
    /// Only its shape is seen, in black.
    Silhouette {
        /// Share of it that is left.
        opacity: f32,
        /// Side left out, or nothing when its meshes say it.
        culling: Option<FaceCulling>,
    },
}
