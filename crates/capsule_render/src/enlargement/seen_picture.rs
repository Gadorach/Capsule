use std::sync::Weak;

use super::{PictureUse, WaitingPicture};

/// A picture that has been seen, unless nothing shows it any more.
#[derive(Debug)]
pub(crate) struct SeenPicture {
    pub(super) picture: Weak<WaitingPicture>,
    pub(super) shown: PictureUse,
}
