use serde::{Deserialize, Serialize};

/// A change of the mouth of someone who speaks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MouthStep {
    /// Seconds since the start of the clip.
    pub time: f64,
    /// Number of the drawing of the mouth, 0 being closed. The disc's
    /// -1 marker leaves the movement to the screen's speaking animation.
    pub picture: u32,
}

impl MouthStep {
    /// The pose active when the recording has played for `seconds`, or
    /// `None` for the fallback animation. Hold the first pose until its key.
    #[must_use]
    pub fn picture_at(steps: &[Self], seconds: f64) -> Option<u32> {
        let step = steps
            .iter()
            .rev()
            .find(|step| step.time <= seconds)
            .or(steps.first())?;
        (step.picture != u32::MAX).then_some(step.picture)
    }
}
