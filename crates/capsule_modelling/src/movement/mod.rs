//! The keys of the movements: which ones there are, and what the player does to them.

mod key_clipboard;
mod key_edit;
mod key_kind;
mod key_owner;
mod key_place;
mod key_presence;
mod key_property;
mod key_selection;
mod key_target;
mod key_track;
mod moment;
#[cfg(test)]
pub(crate) mod testing;
mod track_edit;

pub use key_clipboard::KeyClipboard;
pub use key_edit::KeyEdit;
pub use key_kind::KeyKind;
pub use key_owner::KeyOwner;
pub use key_place::KeyPlace;
pub use key_presence::KeyPresence;
pub use key_property::KeyProperty;
pub use key_selection::KeySelection;
pub use key_target::KeyTarget;
pub use key_track::KeyTrack;
pub(crate) use key_track::forget_still;
pub use moment::Moment;
pub(crate) use track_edit::{align_tracks, close_track, line_key, put_key};
