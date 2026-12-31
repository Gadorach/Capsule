use bytemuck::{Pod, Zeroable};
use capsule_model::scene::FittingChange;
use glam::{Vec2, Vec3};

use crate::scene::SceneInstance;

/// All the lights of the scene reach an instance.
const EVERY_LIGHT: u32 = u32::MAX;

/// What the vertices of an instance have in common, as the graphics card reads it.
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
pub(super) struct InstanceUniform {
    /// Colour added to all of its colours.
    glow: Vec3,
    /// Position of the first joint of its model among those of the scene.
    ///
    /// The joints of a vertex are counted from the start of the model, and the sum wraps around on the card.
    first_joint: u32,
    /// Share of the fog that reaches it.
    haze: f32,
    /// Whether some of its places go with the sides of the picture.
    has_sides: u32,
    /// What its places on the picture are multiplied by.
    scale: Vec2,
    /// What is added to them.
    shift: Vec2,
    /// How far the places that go with the sides go towards them.
    room: Vec2,
    /// The places under it go with the left side or with the bottom.
    lower: Vec2,
    /// Those from it on go with the right side or with the top.
    upper: Vec2,
    /// How far from the middle a place reaches the side.
    edge: Vec2,
    /// Position of the only light that reaches it, or `EVERY_LIGHT`.
    only_light: u32,
    padding: u32,
}

impl InstanceUniform {
    /// An instance whose joints come after `joints` others, on a picture that shows `spread` times what the original
    /// does.
    pub(super) fn new(instance: &SceneInstance, joints: usize, spread: Vec2) -> Self {
        let FittingChange { scale, shift, sides } = instance.fitting.change(spread);
        Self {
            glow: instance.glow,
            first_joint: (joints as u32).wrapping_sub(instance.first_joint as u32),
            haze: if instance.is_in_fog { 1.0 } else { 0.0 },
            has_sides: sides.is_some().into(),
            scale,
            shift,
            room: sides.map_or(Vec2::ZERO, |sides| sides.room),
            lower: sides.map_or(Vec2::ZERO, |sides| sides.lower),
            upper: sides.map_or(Vec2::ZERO, |sides| sides.upper),
            edge: sides.map_or(Vec2::ZERO, |sides| sides.edge),
            only_light: instance.only_light.map_or(EVERY_LIGHT, |light| light as u32),
            padding: 0,
        }
    }
}
