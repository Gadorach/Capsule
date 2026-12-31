//! Where the mixed sounds go: the speakers or a file.

mod output_device;
mod output_error;
mod recorder;
mod recorder_error;
mod speakers;

pub use output_device::OutputDevice;
pub use output_error::OutputError;
pub use recorder::Recorder;
pub use recorder_error::RecorderError;
pub use speakers::Speakers;
