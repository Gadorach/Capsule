//! Animation clips.

mod animation_clip;
mod animation_set;
mod channel_kind;
mod clip_key;
mod decode;
mod joint_channel;
mod joint_tracks;
mod keyframe;
mod track;
mod track_decoder;
mod track_encoder;

pub use animation_clip::AnimationClip;
pub(crate) use animation_clip::FRAMES_PER_SECOND;
pub use animation_set::AnimationSet;
pub use channel_kind::ChannelKind;
pub use clip_key::ClipKey;
pub use joint_channel::JointChannel;
pub use joint_tracks::{JointTracks, VectorTrack};
pub use keyframe::{Interpolation, Keyframe};
pub use track::Track;
pub(crate) use track_decoder::{animation_length, decode_tracks};
pub(crate) use track_encoder::{encode_still, encode_tracks};
