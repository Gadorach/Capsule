use capsule_model::material::Material;

/// A material of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct DocumentMaterial {
    /// Its name, if it has any.
    pub name: Option<String>,
    /// What it is made of.
    pub material: Material,
    /// The material of the file it started as, if it has been added as a copy of one.
    pub source: Option<usize>,
}
