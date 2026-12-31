use capsule_content::definition::contents::LayerPlace;

/// The layer whose world is the one of a screen.
#[derive(Debug, Clone, PartialEq)]
pub struct MainLayer {
    /// Which one it is.
    pub place: LayerPlace,
    /// How far from its camera the picture of the player is hung, where the flat layers are.
    pub distance: f32,
}
