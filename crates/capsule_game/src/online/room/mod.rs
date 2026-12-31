//! The room where the computers of a party play a game together.

mod contest_arguments;
mod gathered_room;
mod room_end;
mod room_origin;
mod room_start;
mod shared_setup;

use contest_arguments::contest_arguments;
pub use gathered_room::{GatheredRoom, GatheringStep};
pub use room_end::RoomEnd;
pub use room_origin::RoomOrigin;
pub use room_start::RoomStart;
use shared_setup::SharedSetup;
