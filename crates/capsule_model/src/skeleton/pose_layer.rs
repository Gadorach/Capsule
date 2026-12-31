use super::ClipMoment;

/// What some joints, or all of them, play.
#[derive(Debug, Clone)]
pub struct PoseLayer<'a> {
    /// Moment to show, or `None` for the joints at rest.
    pub moment: Option<ClipMoment<'a>>,
    /// Moments the pose is leaving, the last one first, and the share of each that remains in the one after it, from 0 to 1.
    pub leaving: Vec<(ClipMoment<'a>, f32)>,
    /// Slots of the joints that play it, or `None` for every joint.
    pub slots: Option<&'a [usize]>,
}

impl PoseLayer<'_> {
    /// Whether the layer moves the joint of a slot.
    pub(super) fn covers(&self, slot: Option<usize>) -> bool {
        match (self.slots, slot) {
            (None, _) => true,
            (Some(slots), Some(slot)) => slots.contains(&slot),
            (Some(_), None) => false,
        }
    }
}
