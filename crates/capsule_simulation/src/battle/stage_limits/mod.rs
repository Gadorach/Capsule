//! How the stage keeps the bodies out of its walls and of its ceilings, over its floor and between its sides.

mod kept_bodies;
mod kept_body;
mod pile;
mod stage_keeper;

use kept_bodies::KeptBodies;
pub(super) use kept_body::KeptBody;
use pile::Pile;
pub(super) use stage_keeper::StageKeeper;
