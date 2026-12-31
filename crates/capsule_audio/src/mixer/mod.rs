//! Adds up the music, the voices and the short sounds.

mod effect;
mod effect_voice;
mod levels;
mod pending_sound;
mod ramp;
mod resampler;
mod sound_mixer;
mod source;
mod speech;
mod track;

pub use effect::{Effect, EffectLayer, EffectOrigin};
pub use levels::Levels;
pub use pending_sound::PendingSound;
pub use sound_mixer::{MusicFade, SoundMixer};
pub use speech::Speech;
