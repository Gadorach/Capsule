//! A game that several computers play, as each of them sees it.

mod game_exchange;
mod game_link;
mod game_news;
mod game_order;
mod obeyed_orders;
mod running_game;

pub use game_link::{GameLink, OthersLost};
pub use game_news::GameNews;
pub(crate) use obeyed_orders::ObeyedOrders;
pub(crate) use running_game::RunningGame;
