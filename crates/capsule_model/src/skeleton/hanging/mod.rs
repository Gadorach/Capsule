//! Joints that hang one from another and swing as their model moves: tails, scarves, capes and skirts.

mod chain_guard;
mod chain_link;
mod chain_moment;
mod chain_state;
mod hanging_chain;

pub use chain_guard::ChainGuard;
pub use chain_link::ChainLink;
pub use chain_moment::ChainMoment;
pub use chain_state::ChainState;
pub use hanging_chain::HangingChain;
