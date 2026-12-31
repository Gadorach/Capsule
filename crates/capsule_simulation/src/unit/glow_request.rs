use capsule_content::definition::common::DefinitionId;

/// A colour a unit asks to be added to its own for a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlowRequest {
    /// The colour.
    pub glow: DefinitionId,
    /// When it is seen.
    pub manner: GlowManner,
}

/// When a colour added to a unit is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowManner {
    /// At once, instead of the one before.
    AtOnce,
    /// Once the one before is over.
    Afterwards,
    /// While there is no other, for as long as it lasts.
    Behind,
}
