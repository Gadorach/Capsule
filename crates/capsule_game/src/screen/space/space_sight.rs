use std::collections::BTreeSet;

use capsule_content::definition::contents::LayerPlace;
use capsule_render::overlay::OverlayLayer;
use capsule_render::scene::CameraView;
use glam::Vec2;

use super::MainLayer;
use crate::screen::ScreenPiece;

/// How the world of a screen is looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceSight {
    /// Where it is seen from.
    pub camera: CameraView,
    /// The layer whose world it is, or nothing for the first one that has a camera.
    pub main: Option<MainLayer>,
    /// The layers that are left out.
    pub hidden: BTreeSet<LayerPlace>,
    /// What is under everything.
    pub floor: Option<OverlayLayer>,
    /// The piece under the mouse, whose edges are drawn.
    pub pointed: Option<ScreenPiece>,
    /// The piece the player works on, whose edges are drawn over the others.
    pub selected: Option<ScreenPiece>,
    /// Width and height of what the picture of the player shows, 1 being those of what the original shows.
    pub spread: Vec2,
    /// What is over everything.
    pub overlay: Option<OverlayLayer>,
}
