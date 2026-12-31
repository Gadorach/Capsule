use crate::definition::borg::{FootPlanting, PlantedFeet};

/// Bits of the first byte that say what the feet do.
const WAY_BITS: u8 = 0x0f;
const FOLLOW: u8 = 0;
const DROP: u8 = 1;
const LIFT: u8 = 2;
/// Bits of the second byte that say how high a foot can be, in twos.
const REACH_BITS: u8 = 0x0f;
const REACH_UNIT: f32 = 2.0;
/// Bits of the first byte that say what the head does.
const HEAD_BITS: u8 = 0xf0;
const HELD_HEAD: u8 = 0x10;
/// First of the bits that keep the feet from turning with the ground.
const STIFF_FEET: usize = 4;
/// First of the bits that leave the feet where the clip puts them.
const FREE_FEET: usize = 6;
/// Feet that have bits.
const FEET: usize = 2;

/// Reads how the legs meet the ground from the two bytes a clip has for it.
pub(super) fn foot_planting(way: u8, feet: u8) -> FootPlanting {
    let planted = || {
        let feet_from = |first_bit: usize| (0..FEET).filter(move |foot| feet >> (first_bit + foot) & 1 != 0);
        PlantedFeet {
            reach: f32::from(feet & REACH_BITS) * REACH_UNIT,
            free: feet_from(FREE_FEET).collect(),
            stiff: feet_from(STIFF_FEET).collect(),
        }
    };
    match way & WAY_BITS {
        FOLLOW => FootPlanting::Follow(planted()),
        DROP => FootPlanting::Drop,
        LIFT => FootPlanting::Lift(planted()),
        _ => FootPlanting::Release,
    }
}

/// Whether the head stays turned as it is, from the first byte a clip has for its legs.
pub(super) const fn holds_head(way: u8) -> bool {
    way & HEAD_BITS == HELD_HEAD
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANTED: PlantedFeet = PlantedFeet {
        reach: 10.0,
        free: Vec::new(),
        stiff: Vec::new(),
    };

    #[test]
    fn a_clip_says_what_its_feet_do() {
        assert_eq!(foot_planting(0, 5), FootPlanting::Follow(PLANTED));
        assert_eq!(foot_planting(2, 5), FootPlanting::Lift(PLANTED));
        assert_eq!(foot_planting(1, 5), FootPlanting::Drop);
        assert_eq!(foot_planting(3, 5), FootPlanting::Release);
        assert_eq!(foot_planting(0x13, 5), FootPlanting::Release);
    }

    #[test]
    fn a_clip_can_hold_the_head() {
        assert_eq!(
            [0x00, 0x03, 0x13, 0x10, 0x20].map(holds_head),
            [false, false, true, true, false]
        );
    }

    #[test]
    fn some_feet_are_left_alone() {
        let planted = |feet| match foot_planting(0, feet) {
            FootPlanting::Follow(planted) => (planted.free, planted.stiff),
            other => panic!("{other:?}"),
        };
        assert_eq!(planted(0x35), (Vec::new(), vec![0, 1]));
        assert_eq!(planted(0x65), (vec![0], vec![1]));
    }
}
