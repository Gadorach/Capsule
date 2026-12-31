use capsule_content::asset::AssetError;
use capsule_render::device::GraphicsError;
use capsule_screen::shelf::ShelfError;
use capsule_simulation::battle::BattleError;
use thiserror::Error;

/// Why the picture of a borg cannot be made.
#[derive(Debug, Error)]
pub enum PortraitError {
    /// The changes of the icons cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The borg cannot be shown.
    #[error(transparent)]
    Shelf(#[from] ShelfError),
    /// The borg cannot act.
    #[error(transparent)]
    Battle(#[from] BattleError),
    /// The graphics card cannot draw it.
    #[error(transparent)]
    Graphics(#[from] GraphicsError),
    /// The icon has no surface to put the picture on.
    #[error("the icon has no surface")]
    NoSurface,
    /// The pose changes a part that the borg does not hold in it.
    #[error("the borg does not hold its part {part}")]
    NotHeld {
        /// The name of the part.
        part: String,
    },
    /// The pose asks for a picture that has no pixel or too many of them.
    #[error("a picture of {width} by {height} pixels cannot be made")]
    Size {
        /// Its width.
        width: u32,
        /// Its height.
        height: u32,
    },
}
