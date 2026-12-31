use std::collections::BTreeMap;

use super::{AnimationClip, ClipKey};

/// Every clip of an animation file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnimationSet {
    /// Clips by position in the file.
    pub clips: BTreeMap<ClipKey, AnimationClip>,
    /// Position of the clips that have a name.
    pub names: BTreeMap<String, ClipKey>,
}
