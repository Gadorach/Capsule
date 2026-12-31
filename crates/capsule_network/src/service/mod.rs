//! What the server that keeps the accounts, the ranking and the tournaments says to the players, and what they ask it.
//!
//! It tells them whom to meet, and hears from both how it ends.
//! What they say to each other while they play is not here, since they talk to the server as they do to another player then.

use std::time::Duration;

mod bracket_match;
mod contest;
mod contest_kind;
mod contest_number;
mod contest_outcome;
mod contest_report;
mod contest_rules;
mod inner_name;
mod player_request;
mod prize;
mod prize_digest;
mod prize_files;
mod prize_request;
mod ranked_player;
mod server_address;
mod server_message;
mod server_refusal;
mod server_sign_in;
mod server_welcome;
mod standing;
mod tournament_name;
mod tournament_state;
mod tournament_step;
mod verdict;

pub use bracket_match::BracketMatch;
pub use contest::{Contest, ContestPlayer};
pub use contest_kind::ContestKind;
pub use contest_number::ContestNumber;
pub use contest_outcome::ContestOutcome;
pub use contest_report::ContestReport;
pub use contest_rules::ContestRules;
pub use inner_name::is_inside;
pub use player_request::PlayerRequest;
pub use prize::Prize;
pub use prize_digest::PrizeDigest;
pub use prize_files::{PrizeFiles, PrizeFilesError};
pub use prize_request::PrizeRequest;
pub use ranked_player::RankedPlayer;
pub use server_address::{ServerAddress, ServerAddressError};
pub use server_message::ServerMessage;
pub use server_refusal::ServerRefusal;
pub use server_sign_in::ServerSignIn;
pub use server_welcome::ServerWelcome;
pub use standing::Standing;
pub use tournament_name::{TournamentName, TournamentNameError};
pub use tournament_state::TournamentState;
pub use tournament_step::TournamentStep;
pub use verdict::Verdict;

/// What tells the connections for the accounts from those of the parties, its end being the version of the messages.
pub const SERVER_PROTOCOL: &[u8] = b"capsule-server/2";
/// Milliseconds the server or a player says nothing before the other one takes it as gone.
///
/// The players come back by themselves, and lose less by waiting than by coming back.
pub const SERVER_SILENCE_TIME: u32 = 20_000;
/// Longest time everybody takes to say what comes first on a connection.
pub const SERVER_CALL_TIME: Duration = Duration::from_secs(10);
