use crate::animation::AnimationClip;

/// A moment of a clip.
#[derive(Debug, Clone, Copy)]
pub struct ClipMoment<'a> {
    /// The clip.
    pub clip: &'a AnimationClip,
    /// Moment, in frames.
    pub frame: f32,
    /// Size of the body compared with the one the clip was made for.
    pub scale: f32,
    /// For each slot, the slot of the joint on the other side, when left and right are swapped.
    ///
    /// The joints beyond the list stay as they are.
    pub mirrored_joints: Option<&'a [usize]>,
    /// Another clip played at the same frame, and its share of the pose.
    pub mixed: Option<(&'a AnimationClip, f32)>,
}
