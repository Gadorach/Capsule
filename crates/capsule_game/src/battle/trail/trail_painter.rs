use capsule_content::definition::trail::{TrailDefinition, TrailRules};
use capsule_model::scene::Fitting;
use capsule_model::skeleton::SkinnedJoint;
use capsule_model::trail::Ribbon;
use capsule_render::scene::SceneInstance;
use glam::{Affine3A, Vec3};

use super::TrailRibbons;

/// Draws the trails.
#[derive(Debug, Clone, Copy)]
pub struct TrailPainter<'a> {
    /// What they have in common.
    pub rules: &'a TrailRules,
    /// What shows them.
    pub ribbons: &'a TrailRibbons,
    /// Colour of the borg whose weapon leaves them.
    pub colour: Option<&'a str>,
    /// Its team.
    pub team: usize,
    /// Transform to the world of what the places of those that go with their unit are relative to.
    pub base: Affine3A,
}

impl<'a> TrailPainter<'a> {
    /// A trail that goes through some places, from the last one on, if it has any.
    pub fn ribbon(self, definition: &TrailDefinition, places: &[[Vec3; 2]]) -> Option<SceneInstance<'a>> {
        let base = if definition.follows_unit {
            self.base
        } else {
            Affine3A::IDENTITY
        };
        let scene = match definition.picture {
            Some(picture) => self.ribbons.pictures.get(picture)?,
            None => &self.ribbons.plain,
        };
        let model = &scene.scene.model;
        let Ribbon { start, vertices } = Ribbon::through(places, base, model.meshes.first()?)?;
        let tint = self.colour.and_then(|colour| self.rules.tints.get(colour));
        let material = definition.paint(model.materials.first()?, self.team, tint);
        Some(SceneInstance {
            model: &scene.resource,
            first_joint: 0,
            joints: vec![SkinnedJoint::from(Affine3A::from_translation(start))],
            visible_joints: vec![true],
            materials: vec![(0, material)],
            glow: Vec3::ZERO,
            only_light: None,
            is_in_fog: true,
            vertices: vec![(0, vertices)],
            fitting: Fitting::default(),
        })
    }
}
