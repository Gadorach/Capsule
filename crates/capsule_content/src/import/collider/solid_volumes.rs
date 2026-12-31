use capsule_disc::bytes::OutOfBounds;

use super::collider_record::{CAN_BE_STRUCK, CARRIES_UNITS, PUSHES_UNITS};
use super::swing_lists::SwingLists;
use crate::definition::borg::combat::Volume;

/// The volumes of something that stands on a stage.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in crate::import) struct SolidVolumes {
    /// What is hit, and what keeps the units out.
    pub(in crate::import) solids: Vec<Volume>,
    /// What is hit.
    pub(in crate::import) strikable: Vec<Volume>,
    /// What the units stand on.
    pub(in crate::import) platforms: Vec<Volume>,
}

impl SolidVolumes {
    /// Reads a group of volumes of the file every borg shares.
    pub(in crate::import) fn read(file: &[u8], group: usize) -> Result<Self, OutOfBounds> {
        let mut volumes = Self::default();
        for collider in SwingLists::shared(file).colliders(group)? {
            let flags = collider.flags()?;
            // What stands on a stage has no joints.
            let volume = collider.volume()?.map(|volume| Volume {
                joint: None,
                ..volume
            });
            if flags & CAN_BE_STRUCK != 0 {
                volumes.strikable.extend(volume);
            }
            if flags & (CAN_BE_STRUCK | PUSHES_UNITS) != 0 {
                volumes.solids.extend(volume);
            }
            if flags & CARRIES_UNITS != 0 {
                volumes.platforms.extend(volume);
            }
        }
        Ok(volumes)
    }
}
