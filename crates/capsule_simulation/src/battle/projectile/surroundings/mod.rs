//! The units around what has been shot, and what it does with them.

mod bystander;
mod dealings;
mod hold;
mod seen_body;
mod shove;
mod surroundings_state;

pub(crate) use bystander::Bystander;
pub(super) use dealings::Dealings;
use hold::Hold;
use seen_body::SeenBody;
pub(in crate::battle) use shove::Shove;
pub(in crate::battle) use surroundings_state::Surroundings;
