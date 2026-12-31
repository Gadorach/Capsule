use std::collections::HashMap;

use capsule_disc::bytes::{ByteView, OutOfBounds};
use glam::{Affine3A, Vec3};

use super::Joint;
use crate::DecodeError;
use crate::hsd::Archive;

/// Settings of a joint in the file.
pub(crate) const JOINT_FLAGS: usize = 0x04;
/// First joint below a joint in the file.
pub(crate) const JOINT_CHILD: usize = 0x08;
/// Next joint below the same one in the file.
pub(crate) const JOINT_NEXT: usize = 0x0c;
pub(super) const JOINT_ROTATION: usize = 0x14;
pub(super) const JOINT_SCALE: usize = 0x20;
pub(super) const JOINT_TRANSLATION: usize = 0x2c;

/// Word of a borg's wrapper that leads to its slot table.
const WRAPPER_SLOT_TABLE: usize = 0x08;

/// Collects the joints of every part of a model.
pub(crate) struct SkeletonDecoder<'a> {
    archive: &'a Archive<'a>,
    pub(crate) joints: Vec<Joint>,
    /// Transform of each joint at rest, relative to the model.
    pub(crate) bind: Vec<Affine3A>,
    /// Position in the file and position in `joints`, in decoding order.
    pub(crate) order: Vec<usize>,
    positions: HashMap<usize, usize>,
}

impl<'a> SkeletonDecoder<'a> {
    pub(crate) fn new(archive: &'a Archive<'a>) -> Self {
        Self {
            archive,
            joints: Vec::new(),
            bind: Vec::new(),
            order: Vec::new(),
            positions: HashMap::new(),
        }
    }

    /// Position of the joint stored at `offset` in the file.
    pub(crate) fn position(&self, offset: usize) -> Option<usize> {
        self.positions.get(&offset).copied()
    }

    /// Adds the joint stored at `root` and everything below it, parents before children.
    pub(crate) fn add_part(&mut self, root: usize, part: usize) -> Result<(), DecodeError> {
        let mut pending = vec![(root, None)];
        while let Some((offset, parent)) = pending.pop() {
            // A joint met twice belongs to a damaged file and would never end.
            if self.positions.contains_key(&offset) {
                continue;
            }
            let [translation, rotation, scale] = read_placement(self.archive.data(), offset)?;
            let local = Joint::transform(translation, rotation, scale);
            let bind = parent.map_or(local, |parent: usize| self.bind[parent] * local);
            let position = self.joints.len();
            let is_invertible = bind.matrix3.determinant() != 0.0;
            self.joints.push(Joint {
                parent,
                part,
                translation,
                rotation,
                scale,
                inverse_bind: if is_invertible {
                    bind.inverse()
                } else {
                    Affine3A::IDENTITY
                },
            });
            self.bind.push(bind);
            self.order.push(offset);
            self.positions.insert(offset, position);
            // The last one pushed is visited first: a joint's children come before its neighbours.
            if parent.is_some() {
                pending.extend(
                    self.archive
                        .pointer(offset + JOINT_NEXT)
                        .map(|next| (next, parent)),
                );
            }
            pending.extend(
                self.archive
                    .pointer(offset + JOINT_CHILD)
                    .map(|child| (child, Some(position))),
            );
        }
        Ok(())
    }
}

/// Reads the translation, the angles and the scale of the joint stored at `offset`.
fn read_placement(data: ByteView, offset: usize) -> Result<[Vec3; 3], OutOfBounds> {
    let vector = |field: usize| data.vector3(offset + field).map(Vec3::from_array);
    Ok([
        vector(JOINT_TRANSLATION)?,
        vector(JOINT_ROTATION)?,
        vector(JOINT_SCALE)?,
    ])
}

impl Joint {
    /// Reads the transform of the joint stored at `offset`, relative to its parent.
    pub(crate) fn read_transform(data: ByteView, offset: usize) -> Result<Affine3A, OutOfBounds> {
        let [translation, rotation, scale] = read_placement(data, offset)?;
        Ok(Self::transform(translation, rotation, scale))
    }
}

/// For each joint of the body, the number animation clips give it.
///
/// Models without a wrapper number their joints in order.
pub(crate) fn joint_slots(wrapper: ByteView, joint_count: usize) -> Vec<usize> {
    wrapper
        .size(WRAPPER_SLOT_TABLE)
        .ok()
        .filter(|&table| table != 0)
        .and_then(|table| wrapper.slice(table, joint_count).ok())
        .map_or_else(
            || (0..joint_count).collect(),
            |slots| slots.iter().map(|&slot| usize::from(slot)).collect(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::tests_support::build;

    const JOINT_SIZE: usize = 0x40;

    /// Joints given as (child, next), by position.
    fn skeleton(links: &[(Option<usize>, Option<usize>)]) -> Vec<u8> {
        let mut data = vec![0; links.len() * JOINT_SIZE];
        let mut pointers = Vec::new();
        for (index, &(child, next)) in links.iter().enumerate() {
            let start = index * JOINT_SIZE;
            for axis in 0..3 {
                data[start + JOINT_SCALE + axis * 4..][..4].copy_from_slice(&1.0_f32.to_be_bytes());
            }
            data[start + JOINT_TRANSLATION..][..4].copy_from_slice(&1.0_f32.to_be_bytes());
            for (field, target) in [(JOINT_CHILD, child), (JOINT_NEXT, next)] {
                if let Some(target) = target {
                    let word = ((target * JOINT_SIZE) as u32).to_be_bytes();
                    data[start + field..][..4].copy_from_slice(&word);
                    pointers.push((start + field) as u32);
                }
            }
        }
        build(&data, &pointers, &[])
    }

    #[test]
    fn children_come_before_neighbours() {
        let file = skeleton(&[(Some(1), None), (Some(3), Some(2)), (None, None), (None, None)]);
        let archive = Archive::parse(&file).expect("valid archive");
        let mut decoder = SkeletonDecoder::new(&archive);
        decoder.add_part(0, 0).expect("valid skeleton");
        assert_eq!(decoder.order, [0, JOINT_SIZE, 3 * JOINT_SIZE, 2 * JOINT_SIZE]);
        let parents: Vec<_> = decoder.joints.iter().map(|joint| joint.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(0)]);
        assert_eq!(decoder.bind[2].translation.x, 3.0);
    }

    #[test]
    fn a_loop_ends() {
        let file = skeleton(&[(Some(1), None), (Some(0), Some(1))]);
        let archive = Archive::parse(&file).expect("valid archive");
        let mut decoder = SkeletonDecoder::new(&archive);
        decoder.add_part(0, 0).expect("valid skeleton");
        assert_eq!(decoder.joints.len(), 2);
    }

    #[test]
    fn slots_come_from_the_wrapper_when_there_is_one() {
        let mut wrapper = vec![0; 0x20];
        wrapper[WRAPPER_SLOT_TABLE + 3] = 0x10;
        wrapper[0x10..0x13].copy_from_slice(&[0, 2, 1]);
        assert_eq!(joint_slots(ByteView::new(&wrapper), 3), [0, 2, 1]);
        assert_eq!(joint_slots(ByteView::new(&[]), 3), [0, 1, 2]);
    }
}
