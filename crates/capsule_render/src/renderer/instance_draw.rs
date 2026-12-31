use capsule_model::material::{DrawTurn, Material};
use glam::Vec3;
use wgpu::BindGroup;

use crate::model::{DrawCall, StoredMaterial};
use crate::pipeline::PipelineKey;
use crate::scene::{Scene, SceneInstance, TranslucentOrder};

/// A material that replaces one of a model in an instance.
#[derive(Debug)]
pub(super) struct ChangedMaterial<'a> {
    /// Position of the replaced material.
    pub(super) position: usize,
    pub(super) material: &'a Material,
    pub(super) stored: StoredMaterial,
}

/// Triangles of an instance, with the material they have there.
#[derive(Debug)]
pub(super) struct InstanceDraw<'a> {
    /// Position of the instance in the scene.
    pub(super) instance: usize,
    pub(super) call: &'a DrawCall,
    pub(super) pipeline: PipelineKey,
    pub(super) material: &'a BindGroup,
    turn: DrawTurn,
    /// Place in the order of drawing of its turn, the lowest first.
    rank: f32,
}

/// Everything a scene shows, instance by instance.
pub(super) fn instance_draws<'a>(
    scene: &Scene<'a>,
    changed_materials: &'a [Vec<ChangedMaterial<'a>>],
) -> Vec<InstanceDraw<'a>> {
    let mut draws = Vec::new();
    for (index, (instance, changed)) in scene.instances.iter().zip(changed_materials).enumerate() {
        for call in instance
            .model
            .draws
            .iter()
            .filter(|call| is_visible(instance, call))
        {
            let changed = changed.iter().find(|changed| changed.position == call.material);
            let pipeline = changed.map_or(call.pipeline, |changed| {
                PipelineKey::new(changed.material, call.pipeline.culling)
            });
            let own = instance.model.materials.get(call.material);
            if let Some(material) = changed.map(|changed| &changed.stored).or(own) {
                material.see(&instance.model.pictures);
                draws.push(InstanceDraw {
                    instance: index,
                    call,
                    pipeline,
                    material: &material.binding,
                    turn: changed.map_or(call.turn, |changed| changed.material.turn),
                    rank: 0.0,
                });
            }
        }
    }
    draws
}

fn is_visible(instance: &SceneInstance, call: &DrawCall) -> bool {
    let carrier = instance.joint(call.carrier);
    carrier.is_some_and(|carrier| instance.visible_joints.get(carrier) == Some(&true))
}

/// Puts the surfaces in the order of their turns, then in the one the scene asks for.
///
/// The joint that carries a surface gives its distance.
/// The surfaces that are as far as each other, as those of a joint are, stay in the order of the model, which draws a glow from its outer shell to its heart.
pub(super) fn sort_draws(draws: &mut [InstanceDraw], scene: &Scene) {
    let direction = (scene.camera.focus - scene.camera.eye).normalize_or_zero();
    if scene.translucent_order == TranslucentOrder::InTurn {
        return;
    }
    if scene.translucent_order == TranslucentOrder::FarthestFirst {
        for draw in draws.iter_mut().filter(|draw| draw.turn != DrawTurn::First) {
            let instance = &scene.instances[draw.instance];
            let carrier = instance.joint(draw.call.carrier);
            let place = carrier.map_or(Vec3::ZERO, |joint| instance.joints[joint].place);
            draw.rank = -Vec3::dot(place - scene.camera.eye, direction);
        }
    }
    draws.sort_by(|first, second| {
        let turns = first.turn.cmp(&second.turn);
        turns.then_with(|| first.rank.total_cmp(&second.rank))
    });
}
