//! Clips that follow one another, with what happens during them.

mod camera_cue;
mod feet_height;
mod sequence_call;
mod sequence_definition;
mod sequence_step;
mod step_length;

pub use camera_cue::CameraCue;
pub use feet_height::FeetHeight;
pub use sequence_call::SequenceCall;
pub use sequence_definition::SequenceDefinition;
pub use sequence_step::{NO_SWING, SequenceStep};
pub use step_length::StepLength;
