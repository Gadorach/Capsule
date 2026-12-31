use capsule_network::account::PlayerName;

use super::FileQuestion;
use crate::activity::ContentTrial;
use crate::input::bindings::BindingChange;

/// What the game needs from the program.
#[derive(Debug)]
pub(super) enum PlayingRequest {
    /// Let the player choose a file or a folder.
    Choose(FileQuestion),
    /// Change the keys.
    ChangeControls(BindingChange),
    /// Go into the party of a friend.
    Join(PlayerName),
    /// Play for a while with a content that is not written.
    Try(ContentTrial),
    /// Leave.
    Quit,
}
