use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::stream::SoundStream;

/// A sound that another thread may still be reading.
#[derive(Debug)]
pub struct PendingSound(Receiver<Box<dyn SoundStream>>);

/// What is known of a sound that is being read.
#[derive(Debug)]
pub(super) enum Arrival {
    /// It is still being read.
    Awaited,
    /// It is there.
    Ready(Box<dyn SoundStream>),
    /// It cannot be played.
    Lost,
}

impl PendingSound {
    /// A sound, and what gives it once it is read, or tells that it cannot be read when it is dropped.
    #[must_use]
    pub fn new() -> (Sender<Box<dyn SoundStream>>, Self) {
        let (sender, receiver) = channel();
        (sender, Self(receiver))
    }

    /// A sound that is already there.
    #[must_use]
    pub fn ready(sound: Box<dyn SoundStream>) -> Self {
        let (sender, pending) = Self::new();
        // The one that receives it has just been made.
        drop(sender.send(sound));
        pending
    }

    /// Looks whether the sound is there, or waits for it.
    pub(super) fn receive(&self, waits: bool) -> Arrival {
        if waits {
            return self.0.recv().map_or(Arrival::Lost, Arrival::Ready);
        }
        match self.0.try_recv() {
            Ok(stream) => Arrival::Ready(stream),
            Err(TryRecvError::Empty) => Arrival::Awaited,
            Err(TryRecvError::Disconnected) => Arrival::Lost,
        }
    }
}
