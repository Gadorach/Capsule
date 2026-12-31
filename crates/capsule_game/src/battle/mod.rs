//! A battle as the player sees it.

mod battle_cast;
mod battle_error;
mod battle_lights;
mod battle_order;
mod battle_pace;
mod battle_setup;
mod battle_speakers;
mod battle_view;
mod camera;
mod effect;
mod force_loader;
mod jet;
mod loaded_forces;
mod loaded_model;
mod loaded_scene;
mod model_loader;
mod piece_look;
mod piece_veil;
mod posed_figure;
pub mod report;
mod seat;
mod shadow;
mod snapshot;
mod stage;
mod stiff_units;
mod trail;
mod unit_glows;

pub use battle_cast::BattleCast;
pub use battle_error::BattleViewError;
pub use battle_order::BattleOrder;
pub use battle_setup::{BattleSetup, OPPONENT_TEAM, PLAYER_TEAM, UnitChoice};
pub use battle_view::BattleView;
pub use model_loader::ModelLoader;
pub use posed_figure::{FigurePiece, PosedFigure, visible_parts};
#[cfg(test)]
pub use seat::SeatControl;
pub use seat::{TickInputs, ViewAim};
