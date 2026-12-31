use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::collider_record::{
    CAN_BE_AIMED_AT, CAN_BE_STRUCK, CARRIES_UNITS, ColliderRecord, GUARDS, IS_FOLLOWED, IS_KEPT_OUT,
    LIST_END, PUSHES_UNITS, STANDS, STRIKES, STRIKES_MARKED, STRIKES_UNITS,
};
use crate::definition::borg::combat::{SwingHit, SwingShell, SwingSolid};

const SWING_LENGTH: usize = 4;
/// Place of the swings and of their volumes in the file of a borg.
const OWN_LISTS: usize = 0xa20;
const OWN_COLLIDERS: usize = 0xaa0;
/// Place of the swings and of their volumes in the file every borg shares.
const COMMON_LISTS: usize = 0;
const COMMON_COLLIDERS: usize = 0x400;

/// The volumes of the swings of a file, in the order of the disc.
pub(super) struct SwingLists<'a> {
    file: ByteView<'a>,
    lists: usize,
    colliders: usize,
}

impl<'a> SwingLists<'a> {
    /// The swings of a borg.
    pub(super) const fn of_borg(file: &'a [u8]) -> Self {
        Self {
            file: ByteView::new(file),
            lists: OWN_LISTS,
            colliders: OWN_COLLIDERS,
        }
    }

    /// The swings every borg shares.
    pub(super) const fn shared(file: &'a [u8]) -> Self {
        Self {
            file: ByteView::new(file),
            lists: COMMON_LISTS,
            colliders: COMMON_COLLIDERS,
        }
    }

    /// How many swings the file has room for.
    pub(super) const fn count(&self) -> usize {
        (self.colliders - self.lists) / SWING_LENGTH
    }

    /// The volumes of a swing that strike, each with the number of its strike.
    pub(super) fn hits(
        &self,
        swing: usize,
        strike_name: fn(u16) -> String,
    ) -> Result<Vec<(u16, SwingHit)>, OutOfBounds> {
        let hits = self.volumes(swing, STRIKES | STRIKES_UNITS, strike_name)?;
        let hits = hits
            .into_iter()
            .filter(|(_, flags, _)| flags & STRIKES_MARKED == 0);
        Ok(hits.map(|(strike, _, hit)| (strike, hit)).collect())
    }

    /// The volumes of a swing that can be struck or aimed at, each with the number of its strike.
    pub(super) fn shells(
        &self,
        swing: usize,
        strike_name: fn(u16) -> String,
    ) -> Result<Vec<(u16, SwingShell)>, OutOfBounds> {
        let shells = self.volumes(swing, CAN_BE_STRUCK | GUARDS | CAN_BE_AIMED_AT, strike_name)?;
        let shells = shells.into_iter().map(|(strike, flags, hit)| {
            let shell = SwingShell {
                hit,
                guards: flags & GUARDS != 0,
                is_target: flags & CAN_BE_AIMED_AT != 0,
                is_passed_over: flags & (CAN_BE_AIMED_AT | IS_FOLLOWED) == CAN_BE_AIMED_AT,
                is_untouchable: flags & (CAN_BE_STRUCK | GUARDS) == 0,
            };
            (strike, shell)
        });
        Ok(shells.collect())
    }

    /// The volumes of a swing that are solid.
    pub(super) fn solids(&self, swing: usize) -> Result<Vec<SwingSolid>, OutOfBounds> {
        let mut solids = Vec::new();
        for collider in self.colliders(swing)? {
            let flags = collider.flags()?;
            let span = collider.span()?;
            let volume = collider
                .volume()?
                .filter(|_| flags & (PUSHES_UNITS | CARRIES_UNITS | IS_KEPT_OUT | STANDS) != 0);
            solids.extend(volume.map(|volume| SwingSolid {
                volume,
                span,
                pushes: flags & PUSHES_UNITS != 0,
                carries: flags & CARRIES_UNITS != 0,
                is_kept_out: flags & IS_KEPT_OUT != 0,
                stands: flags & STANDS != 0,
            }));
        }
        Ok(solids)
    }

    /// The volumes of a swing that have one of some flags, each with the number of its strike and its flags.
    fn volumes(
        &self,
        swing: usize,
        wanted: u16,
        strike_name: fn(u16) -> String,
    ) -> Result<Vec<(u16, u16, SwingHit)>, OutOfBounds> {
        let mut volumes = Vec::new();
        for collider in self.colliders(swing)? {
            let flags = collider.flags()?;
            if flags & wanted != 0 {
                let hit = collider.hit(strike_name)?;
                volumes.extend(hit.map(|(strike, hit)| (strike, flags, hit)));
            }
        }
        Ok(volumes)
    }

    /// Every volume of a swing.
    pub(super) fn colliders(&self, swing: usize) -> Result<Vec<ColliderRecord<'a>>, OutOfBounds> {
        let list = self.file.slice(self.lists + swing * SWING_LENGTH, SWING_LENGTH)?;
        let colliders = list.iter().take_while(|&&number| number != LIST_END);
        Ok(colliders
            .map(|&number| ColliderRecord::new(self.file, self.colliders, number))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::collider_record::{COLLIDER_SIZE, ENDS_AT};
    use super::*;
    use crate::definition::borg::combat::Shape;

    /// A record that strikes with a sphere around the seventh joint.
    const RECORD: [u8; 10] = [0, 7, 0, 1, 0, 2, 0, 19, 0xff, 0xff];
    const FLAGS: usize = 0x02;
    const SPHERE_RADIUS: usize = 0x18;

    /// A file whose first swing has one volume.
    fn file(flags: u16) -> Vec<u8> {
        let mut file = vec![0; OWN_COLLIDERS + COLLIDER_SIZE];
        file[OWN_LISTS..OWN_COLLIDERS].fill(LIST_END);
        file[OWN_LISTS] = 0;
        file[OWN_COLLIDERS..OWN_COLLIDERS + RECORD.len()].copy_from_slice(&RECORD);
        file[OWN_COLLIDERS + FLAGS..][..2].copy_from_slice(&flags.to_be_bytes());
        file[OWN_COLLIDERS + SPHERE_RADIUS..][..4].copy_from_slice(&60f32.to_be_bytes());
        file
    }

    fn hits(flags: u16) -> [usize; 2] {
        let file = file(flags);
        let lists = SwingLists::of_borg(&file);
        [0, 1].map(|swing| {
            let hits = lists.hits(swing, |strike| format!("strike_{strike}"));
            let hits = hits.expect("a valid file");
            for (strike, hit) in &hits {
                assert_eq!((*strike, hit.strike.as_str()), (2, "strike_2"));
                assert_eq!(
                    (hit.volume.joint, hit.span.starts_at, hit.span.ends_at),
                    (Some(7), 19, None)
                );
                assert_eq!(hit.volume.shape, Shape::Sphere { radius: 60.0 });
            }
            hits.len()
        })
    }

    #[test]
    fn a_swing_lists_the_volumes_that_strike() {
        assert_eq!(hits(STRIKES), [1, 0]);
        assert_eq!(hits(STRIKES_UNITS), [1, 0]);
        assert_eq!(hits(CAN_BE_STRUCK | GUARDS), [0, 0]);
        assert_eq!(hits(STRIKES | CAN_BE_STRUCK | STRIKES_MARKED), [0, 0]);
    }

    #[test]
    fn a_volume_without_a_last_frame_stays_or_leaves_with_its_sequence() {
        let ends = [(12i16, Some(12), false), (-1, None, false), (-2, None, true)];
        for (value, ends_at, leaves_with_sequence) in ends {
            let mut file = file(STRIKES);
            file[OWN_COLLIDERS + ENDS_AT..][..2].copy_from_slice(&value.to_be_bytes());
            let hits = SwingLists::of_borg(&file).hits(0, |strike| format!("strike_{strike}"));
            let span = hits.expect("a valid file")[0].1.span;
            assert_eq!(
                (span.ends_at, span.leaves_with_sequence),
                (ends_at, leaves_with_sequence)
            );
        }
    }

    #[test]
    fn a_swing_lists_the_volumes_that_can_be_struck_or_aimed_at() {
        let shells = |flags| {
            let file = file(flags);
            let shells = SwingLists::of_borg(&file).shells(0, |strike| format!("strike_{strike}"));
            let shells = shells.expect("a valid file").into_iter();
            let shells = shells.map(|(_, shell)| {
                let SwingShell {
                    guards,
                    is_target,
                    is_passed_over,
                    is_untouchable,
                    ..
                } = shell;
                [guards, is_target, is_passed_over, is_untouchable]
            });
            shells.collect::<Vec<_>>()
        };
        let sought = CAN_BE_AIMED_AT | IS_FOLLOWED;
        assert!(shells(STRIKES).is_empty());
        assert_eq!(shells(STRIKES | sought), [[false, true, false, true]]);
        assert_eq!(shells(STRIKES | CAN_BE_STRUCK), [[false; 4]]);
        assert_eq!(shells(CAN_BE_STRUCK | sought), [[false, true, false, false]]);
        assert_eq!(
            shells(CAN_BE_STRUCK | CAN_BE_AIMED_AT),
            [[false, true, true, false]]
        );
        assert_eq!(shells(GUARDS), [[true, false, false, false]]);
    }

    #[test]
    fn each_file_has_its_number_of_swings() {
        assert_eq!(SwingLists::of_borg(&[]).count(), 32);
        assert_eq!(SwingLists::shared(&[]).count(), 256);
    }
}
