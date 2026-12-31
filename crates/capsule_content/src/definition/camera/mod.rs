//! How a battle is seen.

mod around_view;
mod awaited_units;
mod camera_definition;
mod camera_path;
mod camera_shots;
mod end_definition;
mod front_view;
mod held_view;
mod orbit_definition;
mod path_step;
mod path_subject;
mod path_way;
mod roving;
mod shot_rules;
mod swift_follow;
mod target_view;
mod veil_definition;
mod view_layout;

pub use around_view::AroundView;
pub use awaited_units::AwaitedUnits;
pub use camera_definition::CameraDefinition;
pub use camera_path::CameraPath;
pub use camera_shots::{CameraShot, CameraShots, ShotFrame};
pub use end_definition::EndDefinition;
pub use front_view::FrontView;
pub use held_view::HeldView;
pub use orbit_definition::OrbitDefinition;
pub use path_step::PathStep;
pub use path_subject::PathSubject;
pub use path_way::PathWay;
pub use roving::{
    ApproachShot, BesideShot, DrawnTurn, DriftShot, RovingDefinition, RovingShot, ShotDistance, StillShot,
    TravelShot,
};
pub use shot_rules::ShotRules;
pub use swift_follow::SwiftFollow;
pub use target_view::{DistanceFollow, TargetView};
pub use veil_definition::VeilDefinition;
pub use view_layout::ViewLayout;
