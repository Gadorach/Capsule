//! Makes the pictures of the models larger, in a thread of its own, once they are seen.

mod enlargement_error;
mod layer_numbers;
mod network_area;
mod network_passes;
mod picture_enlarger;
mod picture_source;
mod picture_stretcher;
mod picture_tile;
mod picture_use;
mod seen_picture;
mod waiting_picture;
mod work_pace;

pub use enlargement_error::EnlargementError;
use network_passes::NetworkPasses;
pub(crate) use picture_enlarger::PictureEnlarger;
use picture_source::PictureSource;
use picture_stretcher::PictureStretcher;
use picture_tile::PictureTile;
pub(crate) use picture_use::PictureUse;
use seen_picture::SeenPicture;
pub(crate) use waiting_picture::WaitingPicture;
use work_pace::WorkPace;

/// Pixels that take the place of each one of a picture, on each axis.
pub(crate) const ENLARGEMENT: u32 = 2;
