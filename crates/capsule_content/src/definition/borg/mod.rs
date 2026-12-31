//! A robot the player can control.

pub mod attack;
mod body_definition;
mod body_point;
mod borg_camera;
mod borg_definition;
mod borg_sheet;
mod carry_rule;
pub mod chain;
mod clip_definition;
mod clip_mirror;
mod clip_place;
pub mod combat;
mod end_view;
mod feet_definition;
mod foot_planting;
mod fusion_definition;
mod fusion_result;
mod leg_definition;
mod level_growth;
mod meeting_place;
mod movement;
pub mod part;
mod planted_feet;
mod role_view;
pub mod sequence;
mod size_bounds;
pub mod sounds;
mod stray_levels;
pub mod tactics;

pub use body_definition::BodyDefinition;
pub use body_point::BodyPoint;
pub use borg_camera::BorgCamera;
pub use borg_definition::BorgDefinition;
pub use borg_sheet::BorgSheet;
pub use carry_rule::CarryRule;
pub use clip_definition::ClipDefinition;
pub use clip_mirror::ClipMirror;
pub use clip_place::{ClipPlace, TurnedClips};
pub use end_view::EndView;
pub use feet_definition::FeetDefinition;
pub use foot_planting::FootPlanting;
pub use fusion_definition::FusionDefinition;
pub use fusion_result::FusionResult;
pub use leg_definition::LegDefinition;
pub use level_growth::LevelGrowth;
pub use meeting_place::MeetingPlace;
pub use movement::{
    AirJump, Boost, Circling, Dash, DashStep, Gauge, Gravity, Jetpack, Jump, MovementDefinition, Run,
    SpeedLimits, Walk,
};
pub use planted_feet::PlantedFeet;
pub use role_view::RoleView;
pub use size_bounds::SizeBounds;
pub use stray_levels::{StrayLevels, StrayPlace};
