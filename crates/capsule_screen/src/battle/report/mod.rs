//! The battle state given to screen scripts by each frontend.

mod aimers;
mod battle_report;
mod blow_report;
mod borg_report;
mod event_report;
mod hit_mark;
mod projectile_report;
mod seat_report;
mod team_report;
mod thing_report;
mod unit_report;

pub use battle_report::{BattleReport, ReportRequest};
pub use blow_report::BlowReport;
pub use borg_report::BorgReport;
pub use event_report::EventReport;
pub use hit_mark::HitMark;
pub use projectile_report::ProjectileReport;
pub use seat_report::{SeatReport, SeenSeat};
pub use team_report::TeamReport;
pub use thing_report::ThingReport;
pub use unit_report::UnitReport;
