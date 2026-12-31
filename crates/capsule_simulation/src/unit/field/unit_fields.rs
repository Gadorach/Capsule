use super::action_fields::ACTION_FIELDS;
use super::clip_fields::CLIP_FIELDS;
use super::force_fields::FORCE_FIELDS;
use super::hit_fields::HIT_FIELDS;
use super::motion_fields::MOTION_FIELDS;
use super::sense_fields::SENSE_FIELDS;
use super::shape_fields::SHAPE_FIELDS;
use super::target_fields::TARGET_FIELDS;
use super::weapon_fields::WEAPON_FIELDS;
use crate::script::ScriptField;
use crate::unit::UnitState;

/// The fields of a unit, by what they are about.
const GROUPS: &[&[ScriptField<UnitState>]] = &[
    MOTION_FIELDS,
    CLIP_FIELDS,
    SHAPE_FIELDS,
    ACTION_FIELDS,
    HIT_FIELDS,
    FORCE_FIELDS,
    WEAPON_FIELDS,
    TARGET_FIELDS,
    SENSE_FIELDS,
];

/// Everything the scripts can read in a unit, and maybe change.
pub(crate) fn unit_fields() -> impl Iterator<Item = &'static ScriptField<UnitState>> + Clone {
    GROUPS.iter().copied().flatten()
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rhai::{Dynamic, Map};

    use super::*;

    #[test]
    fn a_turn_needs_the_number_of_its_joint() {
        let mut unit = UnitState::default();
        let turn = ScriptField::find(unit_fields(), "joint_turns").expect("a field");
        let write = turn.write.expect("a field that changes");
        let turns = |joint: &str| Map::from([(joint.into(), Dynamic::from_int(30))]);
        write(&mut unit, turns("7").into()).expect("a turn");
        assert_eq!(unit.body.joint_turns.get(&7), Some(&30.0));
        assert!(write(&mut unit, turns("hand").into()).is_err());
    }

    #[test]
    fn a_joint_takes_an_angle_a_shift_and_a_size_for_each_axis() {
        let mut unit = UnitState::default();
        let mut write = |name: &str, value: Dynamic| {
            let field = ScriptField::find(unit_fields(), name).expect("a field");
            let joints = Map::from([("7".into(), value)]);
            field.write.expect("a field that changes")(&mut unit, joints.into())
        };
        let triple = || Dynamic::from_array([1, 2, 3].map(Dynamic::from_int).to_vec());
        write("joint_sizes", Dynamic::from_float(0.5)).expect("one size");
        write("joint_angles", triple()).expect("three angles");
        assert!(write("joint_angles", Dynamic::from_float(0.5)).is_err());
        write("joint_shifts", triple()).expect("three distances");
        assert_eq!(unit.joint_sizes[&7], Vec3::splat(0.5));
        assert_eq!(unit.joint_angles[&7], Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(unit.joint_shifts[&7], unit.joint_angles[&7]);
    }

    #[test]
    fn a_unit_can_have_joints_that_nothing_hits() {
        let mut unit = UnitState::default();
        let exposed = ScriptField::find(unit_fields(), "exposed_joints").expect("a field");
        assert!((exposed.read)(&unit).is_unit());
        let write = exposed.write.expect("a field that changes");
        write(&mut unit, Dynamic::from_array(vec![13.into()])).expect("a list");
        assert_eq!(unit.exposed_joints, Some(vec![13]));
        write(&mut unit, Dynamic::UNIT).expect("nothing");
        assert_eq!(unit.exposed_joints, None);
    }

    #[test]
    fn a_unit_can_lead_what_it_lifts_somewhere() {
        let mut unit = UnitState::default();
        let leads_to = ScriptField::find(unit_fields(), "leads_to").expect("a field");
        let write = leads_to.write.expect("a field that changes");
        write(&mut unit, Dynamic::from(Vec3::Y)).expect("a place");
        assert_eq!(unit.leads_to, Some(Vec3::Y));
        write(&mut unit, Dynamic::UNIT).expect("nowhere");
        assert_eq!(unit.leads_to, None);
    }

    #[test]
    fn a_unit_can_strike_from_farther() {
        let mut unit = UnitState::default();
        let ranges = ScriptField::find(unit_fields(), "ranges").expect("a field");
        let mut changed = (ranges.read)(&unit).cast::<Map>();
        changed.insert("near".into(), Dynamic::from_float(500.0));
        let write = ranges.write.expect("a field that changes");
        write(&mut unit, changed.into()).expect("ranges");
        assert_eq!((unit.ranges.near, unit.ranges.shot), (500.0, 0.0));
    }

    #[test]
    fn whole_numbers_are_numbers() {
        let mut unit = UnitState::default();
        let speed = ScriptField::find(unit_fields(), "speed")
            .and_then(|field| field.write)
            .expect("a field");
        speed(&mut unit, Dynamic::from_int(3)).expect("a number");
        assert_eq!(unit.speed, 3.0);
        assert!(speed(&mut unit, true.into()).is_err());
    }

    #[test]
    fn names_are_unique() {
        for (index, field) in unit_fields().enumerate() {
            let first = unit_fields().position(|other| other.name == field.name);
            assert_eq!(first, Some(index), "{}", field.name);
        }
    }
}
