/// Who speaks for a unit, by the numbers of the voices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnitSpeaker {
    /// The one who leads the unit, if this person has something to say in battle.
    pub leader: Option<i64>,
    /// The borg, unless it is mute.
    pub borg: Option<i64>,
    /// Manner of speaking.
    pub manner: usize,
}
