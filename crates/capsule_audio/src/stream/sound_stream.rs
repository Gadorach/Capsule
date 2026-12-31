use std::fmt::Debug;

/// What the left and the right sides play at one moment, from -1 to 1.
pub type Frame = [f32; 2];

/// A sound that is decoded while it is played.
pub trait SoundStream: Debug + Send {
    /// Number of frames in a second.
    fn rate(&self) -> u32;

    /// Whether the sound has one channel only, which both sides receive.
    fn is_mono(&self) -> bool;

    /// Adds the next frames to those that are already there, and nothing once the sound is over.
    fn decode(&mut self, frames: &mut Vec<Frame>);
}
