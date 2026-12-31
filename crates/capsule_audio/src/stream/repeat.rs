/// Part of a sound that is played again and again, in seconds from its beginning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Repeat {
    /// Where it starts.
    pub start: f64,
    /// Where it ends, or nothing for the end of the sound.
    pub end: Option<f64>,
}

impl Repeat {
    /// The first frame of the part, and the one after its last frame.
    pub(crate) fn frames(self, rate: u32) -> (u64, Option<u64>) {
        let position = |seconds: f64| (seconds.max(0.0) * f64::from(rate)).round() as u64;
        (position(self.start), self.end.map(position))
    }
}
