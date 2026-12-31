use serde::Deserialize;

/// How the chains of some joints swing.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainKind {
    /// Share of the movement of the unit that the joints make at once.
    pub follow_share: f32,
    /// The same share while the unit rises in the air, when it is another one.
    #[serde(default)]
    pub rising_share: Option<f32>,
}
