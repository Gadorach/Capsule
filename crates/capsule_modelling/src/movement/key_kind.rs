use capsule_model::animation::ChannelKind;
use capsule_model::scene::MaterialProperty;

/// What a movement keeps of what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// Everything.
    All,
    /// Something of the joints.
    Joint(ChannelKind),
    /// Something of the materials.
    Material(MaterialProperty),
}
