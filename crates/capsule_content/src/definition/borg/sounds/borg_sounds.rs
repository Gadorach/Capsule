use serde::{Deserialize, Serialize};

use super::BorgHum;
use crate::definition::audio::SoundName;

/// What is heard of a borg besides its clips.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BorgSounds {
    /// Sound of a heavy step and of a landing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tread: Option<SoundName>,
    /// Whether the player who is this borg hears it from close by.
    pub tread_is_near: bool,
    /// Sound of its body when it falls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fall: Option<SoundName>,
    /// Sound of its body when it is thrown against the edge of the stage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rebound: Option<SoundName>,
    /// Sounds it holds as long as it does something.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hums: Vec<BorgHum>,
    /// Name of the sound it holds as long as the power that an attack gives it lasts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<String>,
    /// Whether the borg never says anything by itself.
    pub is_mute: bool,
}
