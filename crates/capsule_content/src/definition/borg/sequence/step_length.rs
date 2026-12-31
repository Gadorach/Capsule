use serde::{Deserialize, Serialize};

/// What ends a step of a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepLength {
    /// The end of the clip, or the first time it goes back when it loops.
    #[default]
    Clip,
    /// Nothing: only another action stops the step.
    Forever,
    /// A frame of the clip.
    Frame(f32),
    /// A number of frames before the end of the clip.
    FramesBeforeEnd(f32),
    /// A share of the clip, from 0 to 1.
    Share(f32),
    /// Ticks since the clip started.
    ClipTicks(f32),
    /// Ticks since the step started, the clip staying where it is.
    Ticks(f32),
}
