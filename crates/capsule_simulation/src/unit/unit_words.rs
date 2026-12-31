use serde::Deserialize;

/// Something a unit says with a voice that is not the one of the other borgs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitWords {
    /// Number of the voice.
    pub speaker: i64,
    /// Numbers of the clips, one of which is said.
    pub clips: Vec<i64>,
    /// Whether all of them are said instead, one after the other, while this voice says nothing else.
    #[serde(default)]
    pub is_talk: bool,
    /// Ticks before a talk is heard.
    #[serde(default)]
    pub delay_ticks: u32,
}
