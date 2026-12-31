/// What the movement changes with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyOwner {
    /// A joint, by its position in the part.
    Joint(usize),
    /// A material, by its position in the model.
    Material(usize),
}
