//! What is heard of a battle, from where the cameras are.

mod listener;
mod unit_request;

pub(super) use capsule_simulation::sound::{BattleVoices, HeldChange, HeldSounds, Talks};
pub use capsule_simulation::sound::{SoundPlace, SpeechRequest, UnitSpeaker};
pub use listener::Listener;
pub use unit_request::UnitRequest;
