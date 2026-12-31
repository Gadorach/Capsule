use glam::Vec3;
use rhai::{Dynamic, INT, ImmutableString, Map};

use crate::angle::Heading;

/// What a unit knows of the one it becomes one with, or is one with.
#[derive(Debug, Clone, PartialEq)]
pub struct PartnerState {
    /// Whether the other one is the one that leads.
    pub leads: bool,
    /// Where the other one is.
    pub position: Vec3,
    /// Way the other one faces.
    pub facing: Heading,
    /// Height of the other one.
    pub height: f32,
    /// What the size of the other one is multiplied by.
    pub size: f32,
    /// Stance of the other one.
    pub stance: ImmutableString,
    /// What the other one does, by its role.
    pub role: ImmutableString,
    /// Whether a player moves the other one.
    pub is_played: bool,
    /// Whether the other one is ready for what both do together.
    pub is_ready: bool,
    /// How far the other one is in what brings them together.
    pub fusion_step: INT,
    /// The ground halfway between the two.
    pub middle: Vec3,
    /// What the one that leads aims at, if it has a target.
    pub aim: Option<Vec3>,
}

impl PartnerState {
    /// The partner as the scripts see it.
    pub(super) fn script_value(&self) -> Dynamic {
        let entries: [(&str, Dynamic); 12] = [
            ("leads", self.leads.into()),
            ("position", Dynamic::from(self.position)),
            ("facing", self.facing.degrees().into()),
            ("height", self.height.into()),
            ("size", self.size.into()),
            ("stance", self.stance.clone().into()),
            ("role", self.role.clone().into()),
            ("is_played", self.is_played.into()),
            ("is_ready", self.is_ready.into()),
            ("fusion_step", self.fusion_step.into()),
            ("middle", Dynamic::from(self.middle)),
            ("aim", self.aim.map_or(Dynamic::UNIT, Dynamic::from)),
        ];
        let map: Map = entries
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect();
        map.into()
    }
}
