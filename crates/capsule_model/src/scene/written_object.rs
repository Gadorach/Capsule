/// Surfaces that hang from the same joint and have the same material, already written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct WrittenObject {
    /// Position of the material in the model.
    pub(crate) material: usize,
    /// For each polygon that the console draws, the position in the model of the surface it is of.
    pub(crate) surfaces: Vec<usize>,
}
