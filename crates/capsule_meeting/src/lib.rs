//! What the computers of the players find each other with, for those that are all the same one.
//!
//! Nothing outside this computer reaches it, and what it knows goes with it.

mod directory_server;
mod local_meeting;
mod meeting_error;
mod request;

pub use local_meeting::LocalMeeting;
pub use meeting_error::MeetingError;
