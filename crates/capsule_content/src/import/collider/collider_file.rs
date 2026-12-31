use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::FootSphere;
use super::collider_record::{
    CAN_BE_AIMED_AT, CAN_BE_STRUCK, CARRIES_UNITS, ColliderRecord, IS_FOLLOWED, IS_KEPT_OUT, LIST_END,
    PUSHES_UNITS, STANDS,
};
use crate::definition::borg::combat::Volume;

const BODY_LIST_LENGTH: usize = 0x20;
const BODY_COLLIDERS: usize = 0x20;

/// The volumes of the body of a borg, in the order of the disc.
pub(in crate::import) struct ColliderFile<'a> {
    file: ByteView<'a>,
}

impl<'a> ColliderFile<'a> {
    pub(in crate::import) const fn new(file: &'a [u8]) -> Self {
        Self {
            file: ByteView::new(file),
        }
    }

    /// The sphere at the feet.
    pub(in crate::import) fn foot_sphere(&self) -> Result<FootSphere, OutOfBounds> {
        for collider in self.body_colliders()? {
            if collider.flags()? & STANDS == 0 {
                continue;
            }
            if let Some((height, radius)) = collider.sphere()? {
                return Ok(FootSphere { height, radius });
            }
        }
        Ok(FootSphere::default())
    }

    /// The parts of the body that can be hit.
    pub(in crate::import) fn hurt_volumes(&self) -> Result<Vec<Volume>, OutOfBounds> {
        self.volumes(CAN_BE_STRUCK)
    }

    /// The parts of the body the other borgs aim at, starting with the one they follow.
    pub(in crate::import) fn target_volumes(&self) -> Result<Vec<Volume>, OutOfBounds> {
        let mut volumes = self.volumes(CAN_BE_AIMED_AT | IS_FOLLOWED)?;
        for volume in self.volumes(CAN_BE_AIMED_AT)? {
            if !volumes.contains(&volume) {
                volumes.push(volume);
            }
        }
        Ok(volumes)
    }

    /// The parts of the body that keep the other borgs away.
    pub(in crate::import) fn push_volumes(&self) -> Result<Vec<Volume>, OutOfBounds> {
        self.volumes(PUSHES_UNITS)
    }

    /// The parts of the body the other borgs can stand on.
    pub(in crate::import) fn carry_volumes(&self) -> Result<Vec<Volume>, OutOfBounds> {
        self.volumes(CARRIES_UNITS)
    }

    /// The parts of the body that the walls and the obstacles keep out.
    pub(in crate::import) fn wall_volumes(&self) -> Result<Vec<Volume>, OutOfBounds> {
        self.volumes(IS_KEPT_OUT)
    }

    /// The volumes of the body that have all of some flags.
    fn volumes(&self, flags: u16) -> Result<Vec<Volume>, OutOfBounds> {
        let mut volumes = Vec::new();
        for collider in self.body_colliders()? {
            if collider.flags()? & flags == flags {
                volumes.extend(collider.volume()?);
            }
        }
        Ok(volumes)
    }

    fn body_colliders(&self) -> Result<Vec<ColliderRecord<'a>>, OutOfBounds> {
        let list = self.file.slice(0, BODY_LIST_LENGTH)?;
        let colliders = list.iter().take_while(|&&collider| collider != LIST_END);
        Ok(colliders
            .map(|&collider| ColliderRecord::new(self.file, BODY_COLLIDERS, collider))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::collider_record::{COLLIDER_SIZE, FLAGS};
    use super::*;

    const SPHERE_RADIUS: usize = 0x18;

    fn file(edits: &[(usize, &[u8])]) -> Vec<u8> {
        let mut file = vec![0; BODY_COLLIDERS + 2 * COLLIDER_SIZE];
        file[..BODY_LIST_LENGTH].fill(LIST_END);
        for (start, bytes) in edits {
            file[*start..*start + bytes.len()].copy_from_slice(bytes);
        }
        file
    }

    #[test]
    fn the_feet_are_the_sphere_that_stands() {
        let file = file(&[
            (0, &[0]),
            (BODY_COLLIDERS + FLAGS, &STANDS.to_be_bytes()),
            (BODY_COLLIDERS + SPHERE_RADIUS, &5f32.to_be_bytes()),
        ]);
        let colliders = ColliderFile::new(&file);
        assert_eq!(colliders.foot_sphere().expect("a sphere").radius, 5.0);
        assert!(colliders.hurt_volumes().expect("a valid file").is_empty());
    }

    #[test]
    fn the_part_the_others_follow_comes_first() {
        let second = BODY_COLLIDERS + COLLIDER_SIZE;
        let file = file(&[
            (0, &[0, 1]),
            (BODY_COLLIDERS + FLAGS, &CAN_BE_AIMED_AT.to_be_bytes()),
            (BODY_COLLIDERS + SPHERE_RADIUS, &5f32.to_be_bytes()),
            (second + FLAGS, &(CAN_BE_AIMED_AT | IS_FOLLOWED).to_be_bytes()),
            (second + SPHERE_RADIUS, &3f32.to_be_bytes()),
        ]);
        let parts = ColliderFile::new(&file).target_volumes().expect("a valid file");
        let radii: Vec<f32> = parts.iter().map(|part| part.shape.radius()).collect();
        assert_eq!(radii, [3.0, 5.0]);
    }

    #[test]
    fn a_borg_without_feet_only_stands_on_the_stage() {
        let file = file(&[]);
        let sphere = ColliderFile::new(&file).foot_sphere().expect("a valid file");
        assert_eq!(sphere, FootSphere::default());
    }
}
