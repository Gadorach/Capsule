use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::FeetBinding;
use crate::definition::borg::{FeetDefinition, LegDefinition};

const LEGS: u32 = 0x22;
const LEG_SIZE: u32 = 8;
const MOST_LEGS: u32 = 4;
const LIST_END: u8 = 0xff;
/// Way from the joint of the foot to the one of the thigh, which the one of the knee comes after.
const THIGH: u32 = 1;

/// Reads the feet of a borg of a family in the table of its body.
pub(super) fn read_feet(
    executable: &DolExecutable,
    body: Address,
    binding: &FeetBinding,
    family: u32,
) -> Result<FeetDefinition, DolExecutableError> {
    let mut legs = Vec::new();
    for leg in 0..MOST_LEGS {
        let leg = LEGS + leg * LEG_SIZE;
        let foot = executable.u8(body.offset(leg))?;
        if foot == LIST_END {
            break;
        }
        let to_thigh = executable.i8(body.offset(leg + THIGH))?;
        let foot = usize::from(foot);
        let thigh = foot.saturating_add_signed(to_thigh.into());
        legs.push(LegDefinition {
            thigh,
            knee: thigh + 1,
            foot,
        });
    }
    Ok(FeetDefinition {
        legs,
        hip_joint: binding.hip_joint,
        lands: binding.lands(family),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Address = Address(0x8000_0000);
    const FAMILY: u32 = 3;
    const OTHER_FAMILY: u32 = 5;

    /// What the table of a body that has some feet says, the joint of each one given.
    fn feet(feet: &[u8], family: u32) -> FeetDefinition {
        let mut bytes = vec![0; 0x42];
        for foot in 0..4 {
            let joints = [feet.get(foot).copied().unwrap_or(LIST_END), 0xfe];
            bytes[0x22 + foot * 8..][..2].copy_from_slice(&joints);
        }
        let binding = FeetBinding {
            stances: vec![0],
            landing_on_place: vec![OTHER_FAMILY],
            hip_joint: 1,
        };
        read_feet(&DolExecutable::new([(BODY, bytes)]), BODY, &binding, family).expect("a table")
    }

    #[test]
    fn the_feet_end_where_the_table_says_so() {
        let count = |joints: &[u8]| feet(joints, FAMILY).legs.len();
        assert_eq!([count(&[16, 19]), count(&[]), count(&[2, 5, 8, 11])], [2, 0, 4]);
    }

    #[test]
    fn a_leg_goes_from_its_thigh_to_its_foot() {
        let leg = LegDefinition {
            thigh: 14,
            knee: 15,
            foot: 16,
        };
        assert_eq!(feet(&[16], FAMILY).legs, [leg]);
    }

    #[test]
    fn the_feet_of_some_families_do_not_land_first() {
        let feet = [FAMILY, OTHER_FAMILY].map(|family| feet(&[16], family));
        assert_eq!(feet.each_ref().map(|feet| feet.lands), [true, false]);
        assert_eq!(feet[0].hip_joint, 1);
    }
}
