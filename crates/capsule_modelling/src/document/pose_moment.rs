use capsule_model::skeleton::Attachment;

/// What a model does at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PoseMoment<'a> {
    /// The movement it plays, and the frame it has reached.
    pub movement: Option<(usize, f32)>,
    /// Parts held by the joints of its body, which are given by their numbers in the skeleton every borg shares.
    pub held: &'a [Attachment],
}
