//! What a definition of each kind contains.

pub mod action;
pub mod audio;
pub mod battle;
pub mod behaviour;
pub mod borg;
pub mod campaign;
pub mod common;
pub mod condition;
pub mod contents;
pub mod damage;
pub mod effect;
pub mod form;
pub mod jet;
pub mod obstacle;
pub mod rumble;
pub mod shadow;
pub mod trail;

mod addition_definition;
mod affinity_definition;
mod arrival_definition;
mod burst_definition;
mod camera;
mod definition_kind;
mod dye_definition;
mod exchange_definition;
mod film_definition;
mod force_definition;
mod fusion_rules;
mod glow_definition;
mod ground_tilt_definition;
mod group_definition;
mod head_rules;
mod joint_rules;
mod landing_definition;
mod lettering_definition;
mod light_fade;
mod mind_definition;
mod palette_definition;
mod picture_definition;
mod planting_rules;
mod portrait;
mod presence_definition;
mod repaint_definition;
mod retouch_definition;
mod routine_definition;
mod rule_transition;
mod rules_definition;
mod screen_definition;
mod script_definition;
mod service_definition;
mod shot_change_definition;
mod show_step;
mod stage_decor;
mod stage_definition;
mod stage_returns;
mod stick_push_definition;
mod table_definition;
mod text_definition;
mod time_stop_rules;
mod wedge_definition;

pub use addition_definition::AdditionDefinition;
pub use affinity_definition::AffinityDefinition;
pub use arrival_definition::{ArrivalDefinition, GiantGlow, GiantGrowth};
pub use burst_definition::BurstDefinition;
pub use camera::{
    ApproachShot, AroundView, AwaitedUnits, BesideShot, CameraDefinition, CameraPath, CameraShot,
    CameraShots, DistanceFollow, DrawnTurn, DriftShot, EndDefinition, FrontView, HeldView, OrbitDefinition,
    PathStep, PathSubject, PathWay, RovingDefinition, RovingShot, ShotDistance, ShotFrame, ShotRules,
    StillShot, SwiftFollow, TargetView, TravelShot, VeilDefinition, ViewLayout,
};
pub use definition_kind::{DefinitionKind, UnknownDefinitionKind};
pub use dye_definition::{ColourChange, DyeDefinition};
pub use exchange_definition::{DepartureDefinition, ExchangeDefinition};
pub use film_definition::FilmDefinition;
pub use force_definition::ForceDefinition;
pub use fusion_rules::FusionRules;
pub use glow_definition::{GlowDefinition, GlowKey};
pub use ground_tilt_definition::GroundTiltDefinition;
pub use group_definition::GroupDefinition;
pub use head_rules::HeadRules;
pub use joint_rules::JointRules;
pub use landing_definition::LandingDefinition;
pub use lettering_definition::{FontSource, LetteringDefinition, LetteringFont};
pub use light_fade::LightFade;
pub use mind_definition::MindDefinition;
pub use palette_definition::{LetterColour, PaletteDefinition};
pub use picture_definition::PictureDefinition;
pub use planting_rules::PlantingRules;
pub use portrait::{PortraitDefinition, PortraitLight, PortraitPose};
pub use presence_definition::{
    PresenceDefinition, PresenceMission, PresenceMoment, PresencePicture, PresenceSubject,
};
pub use repaint_definition::RepaintDefinition;
pub use retouch_definition::{PieceRetouch, RetouchDefinition};
pub use routine_definition::RoutineDefinition;
pub use rule_transition::RuleTransition;
pub use rules_definition::RulesDefinition;
pub use screen_definition::ScreenDefinition;
pub use script_definition::ScriptDefinition;
pub use service_definition::{ServiceActivity, ServiceDefinition, ServiceServer};
pub use shot_change_definition::ShotChangeDefinition;
pub use show_step::ShowStep;
pub use stage_decor::StageDecor;
pub use stage_definition::{StageBounds, StageDefinition};
pub use stage_returns::{ReturnArea, ReturnClearing, StageReturns};
pub use stick_push_definition::StickPushDefinition;
pub use table_definition::TableDefinition;
pub use text_definition::TextDefinition;
pub use time_stop_rules::TimeStopRules;
pub use wedge_definition::WedgeDefinition;
