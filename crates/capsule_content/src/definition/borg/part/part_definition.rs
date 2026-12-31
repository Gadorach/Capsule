use std::collections::BTreeMap;

use capsule_model::skeleton::Attachment;
use serde::{Deserialize, Serialize};
use toml::Table;

use super::{DanglingPart, DrawnPart, DrawnPlace, FollowingPart, PartBearer, StreamingPart};
use crate::definition::common::left_out::is_unset;

/// A part of the model held by a joint of the body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartDefinition {
    /// Part of the model, the body being part 0.
    pub part: usize,
    /// Joint of the body that holds the part.
    pub joint: usize,
    /// Angles around X, Y and Z this joint is turned by under it, in degrees.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub joint_rotation: [f32; 3],
    /// Position relative to the joint.
    #[serde(default)]
    pub translation: [f32; 3],
    /// Angles around X, Y and Z, in degrees.
    #[serde(default)]
    pub rotation: [f32; 3],
    /// Whether it turns with the whole body rather than with the joint, which only carries it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_upright: bool,
    /// Whether it always faces the camera.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faces_camera: bool,
    /// Whether it is only seen when the routines of its borg give it a size.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_hidden: bool,
    /// How little it is seen through in some colours of its borg, by colour, from 0 to 1.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub opacities: BTreeMap<String, f32>,
    /// Who shows it.
    #[serde(default, skip_serializing_if = "is_of_unit")]
    pub bearer: PartBearer,
    /// Whether the routines of its borg read where its joint holds it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_followed: bool,
    /// When it is there, or nothing when it always is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<DrawnPart>,
    /// Its other places, each one for some weapons, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub places: BTreeMap<String, DrawnPlace>,
    /// How it floats after the body, or nothing when the joint holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<FollowingPart>,
    /// How it dangles from the joint, whatever its own angles, or nothing when the joint turns it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dangles: Option<DanglingPart>,
    /// How it streams behind the body, whatever its own angles, or nothing when the joint turns it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streams: Option<StreamingPart>,
    /// Swing whose guarding volumes, held by the part, stop the hits as long as it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    /// Values only the routines of its borg read.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub extra: Table,
}

impl PartDefinition {
    /// How a joint of the body holds it, `shown` being the part of the model that is seen.
    #[must_use]
    pub fn attachment(&self, shown: usize) -> Attachment {
        let translation = self.translation.into();
        Attachment {
            joint_rotation: self.joint_rotation.map(f32::to_radians).into(),
            is_upright: self.is_upright,
            ..Attachment::in_degrees(shown, self.joint, translation, self.rotation.into())
        }
    }

    /// The same in another of its places.
    #[must_use]
    pub fn attachment_in(&self, place: &DrawnPlace, shown: usize) -> Attachment {
        let own = self.attachment(shown);
        let (translation, rotation) = (place.translation.into(), place.rotation.into());
        Attachment {
            joint_rotation: own.joint_rotation,
            is_upright: own.is_upright,
            ..Attachment::in_degrees(shown, place.joint, translation, rotation)
        }
    }

    /// The name of the place it has when the unit holds a weapon, 0 being none, or nothing for its usual one.
    #[must_use]
    pub fn place_with(&self, weapon: u32) -> Option<&str> {
        let mut places = self.places.iter();
        let place = places.find(|(_, place)| place.weapons.contains(&weapon));
        place.map(|(name, _)| name.as_str())
    }

    /// How little it is seen through in a colour of its borg, or nothing when it is not.
    #[must_use]
    pub fn opacity_in(&self, colour: &str) -> Option<f32> {
        self.opacities.get(colour).copied()
    }

    /// What its size is multiplied by before the unit has held any weapon, 0 being nothing.
    #[must_use]
    pub fn first_size(&self) -> f32 {
        self.drawn.as_ref().map_or(1.0, DrawnPart::first_size)
    }

    /// Whether its joint does not hold it firmly.
    #[must_use]
    pub const fn is_loose(&self) -> bool {
        self.follows.is_some() || self.dangles.is_some() || self.streams.is_some()
    }
}

fn is_of_unit(bearer: &PartBearer) -> bool {
    *bearer == PartBearer::Unit
}

#[cfg(test)]
mod tests {
    use super::super::PartReturn;
    use super::*;

    fn part(drawn: &str) -> PartDefinition {
        toml::from_str(&format!("part = 3\njoint = 7\n{drawn}")).expect("a valid part")
    }

    #[test]
    fn a_part_is_held_by_its_joint() {
        let held = part("translation = [1.0, 2.0, 3.0]\njoint_rotation = [180.0, 0.0, 0.0]").attachment(5);
        assert_eq!((held.part, held.slot), (5, 7));
        assert_eq!(held.translation.to_array(), [1.0, 2.0, 3.0]);
        assert_eq!(held.joint_rotation.to_array(), [std::f32::consts::PI, 0.0, 0.0]);
        assert_eq!(held.rotation.to_array(), [0.0; 3]);
    }

    #[test]
    fn a_part_leaves_its_place_for_another_one_with_some_weapons() {
        let gun = part(
            "translation = [1.0, 0.0, 0.0]\nplaces.hand = { weapons = [1, 3], joint = 9, translation = [0.0, 2.0, 0.0] }",
        );
        assert_eq!(gun.place_with(0), None);
        assert_eq!(gun.place_with(3), Some("hand"));
        let held = gun.attachment_in(&gun.places["hand"], 5);
        assert_eq!((held.part, held.slot), (5, 9));
        assert_eq!(held.translation.to_array(), [0.0, 2.0, 0.0]);
    }

    #[test]
    fn a_part_is_seen_through_in_the_colours_that_say_so() {
        let clear = part("opacities = { crystal = 0.25 }");
        assert_eq!(clear.opacity_in("crystal"), Some(0.25));
        assert_eq!(clear.opacity_in("normal"), None);
        assert_eq!(part("").opacity_in("crystal"), None);
    }

    #[test]
    fn a_part_is_on_the_unit_unless_it_is_on_its_double() {
        let bearer = |text: &str| part(text).bearer;
        assert!(bearer("").is_unit() && !bearer("").is_double());
        assert!(!bearer("bearer = \"double\"").is_unit() && bearer("bearer = \"double\"").is_double());
        assert!(bearer("bearer = \"both\"").is_unit() && bearer("bearer = \"both\"").is_double());
    }

    #[test]
    fn a_part_tells_when_it_comes_back() {
        let returns = |text: &str| {
            part(&format!("[drawn]\nreturns = {text}"))
                .drawn
                .expect("a drawn part")
                .returns
        };
        assert_eq!(returns("\"at_once\""), Some(PartReturn::AtOnce));
        assert_eq!(
            returns("{ full = \"shot\" }"),
            Some(PartReturn::Full("shot".to_owned()))
        );
        assert_eq!(returns("{ after = 10 }"), Some(PartReturn::After(10)));
    }
}
