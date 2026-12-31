use capsule_content::definition::audio::BattleSoundRules;
use capsule_content::definition::borg::sounds::{BorgHum, HumMovement};

use super::{SequenceState, UnitPose, UnitSound};

/// What decides the sounds a borg holds by itself.
pub(crate) struct UnitHums<'a> {
    pub(crate) rules: &'a BattleSoundRules,
    /// Sounds the borg can hold.
    pub(crate) hums: &'a [BorgHum],
    /// Size of the borg.
    pub(crate) size: f32,
    /// Role its body plays.
    pub(crate) role: &'a str,
    /// Sequence it follows, which says what it uses.
    pub(crate) sequence: &'a SequenceState,
    /// Where its joints were at the end of the last tick.
    pub(crate) previous_pose: &'a UnitPose,
    /// Where its joints are.
    pub(crate) pose: &'a UnitPose,
}

impl UnitHums<'_> {
    /// The sounds it holds in this tick.
    pub(crate) fn heard(&self) -> Vec<UnitSound> {
        let hums = self.hums.iter();
        let is_played = |roles: &[String]| roles.iter().any(|role| role == self.role);
        hums.filter(|hum| hum.roles.is_empty() || is_played(&hum.roles))
            .filter(|hum| !is_played(&hum.quiet_roles))
            .filter(|hum| hum.weapons.is_empty() || hum.weapons.contains(&self.sequence.weapon))
            .filter(|hum| hum.equipment.is_empty() || hum.equipment.contains(&self.sequence.equipment))
            .filter(|hum| hum.movement.is_none_or(|movement| self.moves(movement)))
            .map(|hum| {
                let (small, large) = (hum.small.as_ref(), hum.large.as_ref());
                UnitSound::Held(self.rules.for_size(self.size, &hum.sound, small, large).into())
            })
            .collect()
    }

    /// Whether a joint goes far enough along its own axes.
    fn moves(&self, movement: HumMovement) -> bool {
        let way = self.pose.stride(self.previous_pose, movement.joint);
        way.dot(movement.axis.into()).abs() >= movement.distance
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};

    use super::*;

    fn hum(sound: &str) -> BorgHum {
        BorgHum {
            sound: sound.to_owned(),
            small: None,
            large: None,
            roles: Vec::new(),
            quiet_roles: Vec::new(),
            weapons: Vec::new(),
            equipment: Vec::new(),
            movement: None,
        }
    }

    fn at(place: Vec3) -> UnitPose {
        UnitPose {
            placement: Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2)
                * Affine3A::from_translation(place),
            ..UnitPose::default()
        }
    }

    /// The sounds of a borg whose joint goes `way` in a tick, along its own axes.
    fn heard(hums: Vec<BorgHum>, size: f32, role: &str, way: Vec3) -> Vec<String> {
        names(&hums, size, role, &SequenceState::default(), way)
    }

    fn names(hums: &[BorgHum], size: f32, role: &str, sequence: &SequenceState, way: Vec3) -> Vec<String> {
        let rules = BattleSoundRules {
            small_size: 0.7,
            large_size: 2.0,
            ..BattleSoundRules::default()
        };
        let hums = UnitHums {
            rules: &rules,
            hums,
            size,
            role,
            sequence,
            previous_pose: &at(Vec3::ZERO),
            pose: &at(way),
        };
        let name = |sound| match sound {
            UnitSound::Held(name) => name.to_string(),
            other => panic!("{other:?} is not held"),
        };
        hums.heard().into_iter().map(name).collect()
    }

    #[test]
    fn a_role_makes_a_sound() {
        let rotor = hum("rotor");
        let engine = BorgHum {
            roles: vec!["walk".to_owned()],
            ..hum("engine")
        };
        let flight = BorgHum {
            quiet_roles: vec!["special".to_owned()],
            ..hum("flight")
        };
        let hums = || vec![rotor.clone(), engine.clone(), flight.clone()];
        assert_eq!(
            heard(hums(), 1.0, "walk", Vec3::ZERO),
            ["rotor", "engine", "flight"]
        );
        assert_eq!(heard(hums(), 1.0, "jump", Vec3::ZERO), ["rotor", "flight"]);
        assert_eq!(heard(hums(), 1.0, "special", Vec3::ZERO), ["rotor"]);
    }

    #[test]
    fn what_the_unit_uses_makes_a_sound() {
        let hums = [
            BorgHum {
                weapons: vec![1, 2],
                ..hum("saw")
            },
            BorgHum {
                equipment: vec![2],
                ..hum("wings")
            },
        ];
        let used = |weapon, equipment| {
            let sequence = SequenceState {
                weapon,
                equipment,
                ..SequenceState::default()
            };
            names(&hums, 1.0, "", &sequence, Vec3::ZERO)
        };
        assert!(used(0, 1).is_empty());
        assert_eq!(used(2, 0), ["saw"]);
        assert_eq!(used(1, 2), ["saw", "wings"]);
    }

    #[test]
    fn the_treads_are_heard_while_they_go_forward_or_backward() {
        let treads = || BorgHum {
            small: Some("small".to_owned()),
            large: Some("large".to_owned()),
            movement: Some(HumMovement {
                joint: 0,
                axis: [0.0, 0.0, 1.0],
                distance: 0.5,
            }),
            ..hum("treads")
        };
        assert_eq!(heard(vec![treads()], 1.0, "", Vec3::Z), ["treads"]);
        assert_eq!(heard(vec![treads()], 0.5, "", Vec3::NEG_Z), ["small"]);
        assert_eq!(heard(vec![treads()], 2.5, "", Vec3::Z), ["large"]);
        assert!(heard(vec![treads()], 1.0, "", Vec3::Z * 0.4).is_empty());
        assert!(heard(vec![treads()], 1.0, "", Vec3::X * 5.0).is_empty());
    }
}
