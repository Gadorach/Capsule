//! The battles whose end counts, which only the computers of their players see.

mod judgement;
mod rating;
mod running_contest;

pub use judgement::Judgement;
pub use rating::points_won;
pub use running_contest::RunningContest;
