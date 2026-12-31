use std::sync::Arc;

use capsule_content::asset::PictureReference;
use capsule_content::definition::{PortraitLight, PortraitPose};
use capsule_model::scene::SceneFile;
use capsule_screen::shelf::BorgOnShow;

/// A borg that poses.
#[derive(Debug, Clone, PartialEq)]
pub struct PortraitSubject {
    /// The borg, playing the movement of its pose.
    pub borg: BorgOnShow,
    /// How it poses.
    pub pose: PortraitPose,
    /// What lights it.
    pub light: PortraitLight,
    /// Pixels for each unit of its icon.
    pub density: f32,
    /// Units it can go beyond each side of its icon.
    pub margin: f32,
}

/// The picture of a borg that is asked for.
#[derive(Debug, Clone)]
pub struct PortraitOrder {
    /// The icon.
    pub icon: PictureReference,
    /// The scene of the icon.
    pub scene: Arc<SceneFile>,
    /// The borg.
    pub subject: Arc<PortraitSubject>,
}
