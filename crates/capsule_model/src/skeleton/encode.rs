use glam::Affine3A;

use super::Joint;
use super::decode::{JOINT_CHILD, JOINT_FLAGS, JOINT_NEXT, JOINT_ROTATION, JOINT_SCALE, JOINT_TRANSLATION};
use crate::hsd::ArchiveWriter;

const JOINT_SIZE: usize = 0x40;
/// Leads to the rows that take a vertex from the model at rest to the joint.
const JOINT_INVERSE_BIND: usize = 0x38;
const ROWS: usize = 3;
const COLUMNS: usize = 4;

/// Writes a joint that leads to no other one yet and has no flag, and tells where it is.
pub(crate) fn encode_joint(writer: &mut ArchiveWriter, joint: &Joint) -> usize {
    let structure = writer.structure(JOINT_SIZE);
    writer.set_numbers(structure + JOINT_ROTATION, &joint.rotation.to_array());
    writer.set_numbers(structure + JOINT_SCALE, &joint.scale.to_array());
    writer.set_numbers(structure + JOINT_TRANSLATION, &joint.translation.to_array());
    structure
}

/// Tells what a joint is and what it shows.
pub(crate) fn set_joint_flags(writer: &mut ArchiveWriter, structure: usize, flags: u32) {
    writer.set(structure + JOINT_FLAGS, flags.to_be_bytes());
}

/// Writes how a joint that shares vertices with others is at rest.
pub(crate) fn encode_inverse_bind(writer: &mut ArchiveWriter, structure: usize, inverse_bind: &Affine3A) {
    let rows = writer.structure(ROWS * COLUMNS * size_of::<f32>());
    let matrix = inverse_bind.matrix3;
    for row in 0..ROWS {
        let axes = matrix.row(row).to_array();
        let numbers = [axes[0], axes[1], axes[2], inverse_bind.translation[row]];
        writer.set_numbers(rows + row * size_of_val(&numbers), &numbers);
    }
    writer.point(structure + JOINT_INVERSE_BIND, rows);
}

/// Makes joints follow one another below the one that carries them, if any does.
pub(crate) fn link_joints(writer: &mut ArchiveWriter, parent: usize, children: &[usize]) {
    let first = writer.chain(children, JOINT_NEXT);
    writer.point_to_any(parent + JOINT_CHILD, first);
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::hsd::Archive;
    use crate::skeleton::SkeletonDecoder;

    #[test]
    fn joints_come_back_in_their_order() {
        let joint = |parent, x: f32| Joint {
            parent,
            part: 0,
            translation: Vec3::new(x, 1.0, 2.0),
            rotation: Vec3::new(0.1, 0.2, 0.3),
            scale: Vec3::splat(2.0),
            inverse_bind: Affine3A::IDENTITY,
        };
        let joints = [
            joint(None, 0.0),
            joint(Some(0), 1.0),
            joint(Some(1), 2.0),
            joint(Some(0), 3.0),
        ];
        let mut writer = ArchiveWriter::default();
        let places = joints.each_ref().map(|joint| encode_joint(&mut writer, joint));
        link_joints(&mut writer, places[0], &[places[1], places[3]]);
        link_joints(&mut writer, places[1], &[places[2]]);
        encode_inverse_bind(&mut writer, places[2], &Affine3A::from_translation(Vec3::Y));
        let file = writer.finish(&[]).expect("a small file");
        let archive = Archive::parse(&file).expect("a valid file");
        let mut decoder = SkeletonDecoder::new(&archive);
        decoder.add_part(places[0], 0).expect("a valid skeleton");
        for (read, written) in decoder.joints.iter().zip(&joints) {
            assert_eq!(
                (read.parent, read.translation),
                (written.parent, written.translation)
            );
            assert_eq!((read.rotation, read.scale), (written.rotation, written.scale));
        }
        assert_eq!(decoder.order, places);
        let rows = archive.pointer(places[2] + JOINT_INVERSE_BIND).expect("the rows");
        assert_eq!(archive.data().f32(rows + 7 * size_of::<f32>()), Ok(1.0));
    }
}
