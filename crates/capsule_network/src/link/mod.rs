//! What a computer uses to be online, and what a server uses to keep the parties.

use std::time::Duration;

mod account_choice;
mod dialler;
mod farewell;
mod frame;
mod house_guest;
mod house_keeper;
mod link_end;
mod link_entry;
mod link_error;
mod link_news;
mod link_thread;
mod name_keeper;
mod own_endpoint;
mod peer_event;
mod peer_line;
mod player_link;
mod public_names;
mod server_call;
mod server_event;
mod server_fault;
mod server_line;
mod sign_in;

pub use account_choice::AccountChoice;
pub use frame::{FrameError, read_frame, write_frame};
pub use house_guest::HouseGuest;
pub use house_keeper::HouseKeeper;
pub use link_end::LinkEnd;
pub use link_entry::LinkEntry;
pub use link_error::LinkError;
pub use link_news::LinkNews;
pub use own_endpoint::{EndpointPlan, PROTOCOL, open as open_endpoint};
pub use player_link::PlayerLink;
pub use server_fault::ServerFault;

/// Longest time between two looks at what is to be said again during a game.
const LIVELY_REST: Duration = Duration::from_millis(10);
/// Longest time between two looks at what is to be done the rest of the time.
const QUIET_REST: Duration = Duration::from_millis(250);
/// Time between two measures of how far the others are.
const MEASURE_TIME: Duration = Duration::from_millis(250);
