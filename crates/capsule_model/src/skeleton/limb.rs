/// Two bones that bend, by the slots of their joints in the skeleton every borg shares.
///
/// Each bone goes down the Y axis of its first joint, and the limb bends around the X axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limb {
    /// Where the first bone starts.
    pub start: usize,
    /// Where it bends.
    pub hinge: usize,
    /// Where the second bone ends.
    pub end: usize,
}
