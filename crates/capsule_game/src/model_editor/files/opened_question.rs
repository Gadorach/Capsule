use capsule_modelling::exchange::ImportKind;

/// A file of the player that the model that is open needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenedQuestion {
    /// The picture that takes the place of an image of the model.
    Replacement(usize),
    /// A picture that a material shows over the others.
    Addition {
        /// The material.
        material: usize,
    },
    /// Where to write a copy of an image of the model.
    Copy(usize),
    /// A model whose surfaces go to the one that is open.
    Surfaces(ImportKind),
    /// A model whose movements go to the one that is open.
    Movements,
    /// Where to write a copy of the model that is open.
    Export {
        /// Name of the copy, without its extension.
        name: String,
    },
}
