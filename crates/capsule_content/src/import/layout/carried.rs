/// What something carries that other tables describe, by their records.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Carried {
    /// Its jet, if there is one.
    pub(super) jet: Option<u32>,
    /// Its trails.
    pub(super) trails: Vec<u32>,
}

impl Carried {
    /// The same with what completes it, whose own jet replaces the one it has.
    pub(super) fn completed_by(mut self, other: Self) -> Self {
        self.jet = other.jet.or(self.jet);
        self.trails.extend(other.trails);
        self
    }
}
