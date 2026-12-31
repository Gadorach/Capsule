use capsule_model::skeleton::Pose;

/// Where every joint of the double of a unit is in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct DoublePose {
    /// The joints.
    pub pose: Pose,
    /// Parts of the model it holds, those that it holds elsewhere too being copies of its pose.
    pub held_parts: Vec<usize>,
    /// How little it is seen through, 1 being not at all.
    pub opacity: f32,
}
