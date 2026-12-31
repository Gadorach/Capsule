//! Who speaks, counted in ticks of the game and not in what the speakers have played.

mod spoken_voice;
mod voice_order;
mod voice_register;

pub use spoken_voice::SpokenVoice;
pub use voice_order::VoiceOrder;
pub use voice_register::{VOICE_COUNT, VoiceRegister};
