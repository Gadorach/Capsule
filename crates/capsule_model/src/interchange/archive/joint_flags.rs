use crate::material::{DrawTurn, Material, TextureCoordinates};
use crate::scene::{JOINT_HIDDEN, WrittenJoint};

/// Other joints share vertices with it.
pub(super) const SHARES_VERTICES: u32 = 1 << 0;
/// It carries surfaces that several joints move.
pub(super) const CARRIES_SHARED_SURFACES: u32 = 1 << 1 | 1 << 2;
const IS_LIT: u32 = 1 << 7;
const HAS_REFLECTION: u32 = 1 << 8;
const FACES_CAMERA: u32 = 1 << 9;
const HAS_SPECULAR: u32 = 1 << 16;
const SHOWS_FIRST: u32 = 1 << 18;
const SHOWS_LAST: u32 = 1 << 19;
const SHOWS_MIDDLE: u32 = 1 << 20;
const SHOWS_ANY: u32 = SHOWS_FIRST | SHOWS_MIDDLE | SHOWS_LAST;
/// From what a joint shows to what those below it show too.
const BRANCH_SHIFT: u32 = 10;

/// What a joint is when nothing hangs from it, whether it is hidden or faces the camera.
pub(super) const fn rest_flags(is_hidden: bool, faces_camera: bool) -> u32 {
    let hidden = if is_hidden { JOINT_HIDDEN } else { 0 };
    let facing = if faces_camera { FACES_CAMERA } else { 0 };
    hidden | facing
}

/// What the material of a surface makes the joint that carries it tell.
pub(super) fn material_flags(material: &Material) -> u32 {
    let is_reflected = |coordinates| coordinates == TextureCoordinates::Reflection;
    let mut layers = material.layers.iter();
    let choices = [
        (material.is_lit, IS_LIT),
        (material.has_specular, HAS_SPECULAR),
        (
            layers.any(|layer| is_reflected(layer.coordinates)),
            HAS_REFLECTION,
        ),
    ];
    let turn = match material.turn {
        DrawTurn::First => SHOWS_FIRST,
        DrawTurn::Middle => SHOWS_MIDDLE,
        DrawTurn::Last => SHOWS_LAST,
    };
    let chosen = choices
        .into_iter()
        .filter_map(|(is_chosen, flag)| is_chosen.then_some(flag));
    chosen.fold(turn, |flags, flag| flags | flag)
}

/// Makes each joint tell what those below it show, `flags` being those of the joints of the list.
pub(super) fn tell_branches(joints: &[WrittenJoint], flags: &mut [u32]) {
    // Going up from every joint is quick enough, as no skeleton is deep.
    let mut parents = vec![None; joints.len()];
    for (position, joint) in joints.iter().enumerate() {
        for child in &joint.children {
            parents[*child] = Some(position);
        }
    }
    for position in 0..joints.len() {
        let shown = (flags[position] & SHOWS_ANY) << BRANCH_SHIFT;
        let mut above = Some(position);
        while let Some(joint) = above.filter(|_| shown != 0) {
            flags[joint] |= shown;
            above = parents[joint];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_joints_above_a_surface_tell_that_it_is_there() {
        let joint = |children: &[usize]| WrittenJoint {
            children: children.to_vec(),
            ..WrittenJoint::default()
        };
        let joints = [joint(&[1, 3]), joint(&[2]), joint(&[]), joint(&[])];
        let mut flags = [0, 0, SHOWS_FIRST, SHOWS_LAST];
        tell_branches(&joints, &mut flags);
        let (first, last) = (1 << 28, 1 << 29);
        assert_eq!(
            flags,
            [first | last, first, SHOWS_FIRST | first, SHOWS_LAST | last]
        );
    }

    #[test]
    fn a_material_tells_how_it_is_drawn() {
        let material = Material {
            is_lit: true,
            turn: DrawTurn::Last,
            ..Material::default()
        };
        assert_eq!(material_flags(&material), IS_LIT | SHOWS_LAST);
        let cut = Material {
            turn: DrawTurn::Middle,
            ..material
        };
        assert_eq!(material_flags(&cut), IS_LIT | SHOWS_MIDDLE);
        assert_eq!(rest_flags(true, true), JOINT_HIDDEN | FACES_CAMERA);
    }
}
