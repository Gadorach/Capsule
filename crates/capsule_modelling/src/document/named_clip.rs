use capsule_model::animation::{AnimationClip, ClipKey};

/// A movement of the body, as its file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedClip {
    /// Where it is in the file.
    pub key: ClipKey,
    /// Its name, if it has any.
    pub name: Option<String>,
    /// What it does.
    pub clip: AnimationClip,
}
