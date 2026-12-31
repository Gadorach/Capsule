use capsule_content::definition::shadow::ShadowRules;
use capsule_model::light::{LightKind, SceneLight};
use capsule_simulation::battle::{Battle, BattleUnit};
use capsule_simulation::unit::UnitId;
use glam::Vec3;

use super::PosedShadow;

/// Finds where the shadows of the units are.
#[derive(Debug, Clone, Copy)]
pub struct ShadowCaster<'a> {
    /// How they look.
    pub rules: &'a ShadowRules,
    /// The battle they are in.
    pub battle: &'a Battle,
    /// Way of the light that stretches some of them.
    pub light: Vec3,
}

impl ShadowCaster<'_> {
    /// Way of the light that stretches the shadows of a stage: its last one that comes from afar, its first light aside.
    pub fn light_of(lights: &[SceneLight]) -> Vec3 {
        let mut far = lights.iter().skip(1).filter_map(|light| match light.kind {
            LightKind::Directional { towards } => Some(-towards),
            _ => None,
        });
        far.next_back().unwrap_or(Vec3::Z)
    }

    /// The shadows of a unit.
    pub fn of(&self, id: UnitId, unit: &BattleUnit) -> Vec<PosedShadow> {
        let ground = self
            .battle
            .shadow_ground(id)
            .filter(|_| unit.state().has_shadows());
        let Some(ground) = ground else {
            return Vec::new();
        };
        let unit_size = unit.state().shown_size() * unit.profile().borg.body.bulk;
        let shadows = unit.profile().borg.shadows.iter();
        shadows
            .filter_map(|shadow| {
                let shape = self.rules.shapes.get(&shadow.shape)?;
                let joint = unit.pose().joint(Some(shadow.joint));
                let place = Vec3::from(joint.translation);
                let floor = ground.under(place);
                let height = (place.y - floor.height) / (self.rules.height * unit_size);
                let opacity = self.rules.opacity * (1.0 - height * height);
                (opacity > 0.0).then(|| PosedShadow {
                    shape: shadow.shape.clone(),
                    joint: shadow.joint,
                    centre: place.with_y(floor.height) + floor.normal * self.rules.lift * unit_size,
                    normal: floor.normal,
                    ahead: if shape.follows_light {
                        self.light
                    } else {
                        joint.matrix3.z_axis.into()
                    },
                    size: shadow.size * unit_size,
                    opacity,
                })
            })
            .collect()
    }
}
