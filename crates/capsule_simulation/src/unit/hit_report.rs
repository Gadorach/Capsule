use std::collections::BTreeMap;

use capsule_content::definition::borg::combat::StrikeDefinition;
use glam::Vec3;
use rhai::{Dynamic, INT, Map};

use super::{HitSide, UnitId};
use crate::angle::Heading;

/// A hit, as both sides of it know it.
#[derive(Debug, Clone, PartialEq)]
pub struct HitReport {
    /// The unit that hits.
    pub attacker: UnitId,
    /// The unit that is hit, or nothing when an obstacle is.
    pub victim: Option<UnitId>,
    /// What the hit does.
    pub strike: StrikeDefinition,
    /// Where they touch.
    pub contact: Vec3,
    /// Direction the victim is pushed in.
    pub heading: Heading,
    /// How far up it is pushed, in degrees, or down when this is negative.
    pub rise: f32,
    /// Where the hit comes from, relative to the direction the victim looks at.
    pub side: Heading,
    /// Where they touch, across the body of the victim: positive to its left.
    pub across: f32,
    /// Hit points it takes, whatever is left of them, once it is given.
    pub dealt: f32,
    /// Whether a projectile gives it.
    pub is_shot: bool,
    /// Whether it lands under the centre of the body.
    pub is_low: bool,
    /// Whether both are in the same team.
    pub is_ally: bool,
    /// Whether what is hit guards the victim.
    pub is_guarded: bool,
    /// Whether it lands on a shield that the victim holds.
    pub is_shielded: bool,
    /// Whether the victim withstands what the hit gives.
    pub is_withstood: bool,
    /// Whether it lands on a part of the body that nothing hurts for now.
    pub is_harmless: bool,
    /// Damage multiplier between their affinities.
    pub affinity: f32,
    /// Size of what hits.
    pub scale: f32,
    /// The unit that hits, before the hit.
    pub giver: HitSide,
    /// What is hit, before the hit.
    pub taker: HitSide,
}

impl HitReport {
    /// Whether the hit is one of those that are counted.
    /// A hit that is not felt is not one, nor is a hit on an ally by what even reaches those that burst.
    #[must_use]
    pub const fn counts(&self) -> bool {
        !self.strike.is_unfelt && !(self.is_ally && self.strike.reaches_bursting_allies)
    }

    /// The hit as the scripts see it.
    pub(crate) fn script_value(&self) -> Dynamic {
        let strike = &self.strike;
        let reaction = &strike.reaction;
        let entries: [(&str, Dynamic); 38] = [
            ("damage", strike.damage.into()),
            ("stagger", strike.stagger.into()),
            ("imbalance", strike.imbalance.into()),
            ("combo", strike.combo.into()),
            ("freeze_ticks", INT::from(strike.freeze_ticks).into()),
            ("is_unfelt", strike.is_unfelt.into()),
            ("push", index(strike.push)),
            ("rise", self.rise.into()),
            ("heals", strike.heals.into()),
            ("rumble", strike.rumble.name().into()),
            ("is_ruthless", strike.is_ruthless.into()),
            ("ignores_combo", strike.ignores_combo.into()),
            ("health_curve", index(strike.health_curve)),
            ("energy_curve", index(strike.energy_curve)),
            ("gives", levels(&strike.gives)),
            ("earns", levels(&strike.earns)),
            ("giver", self.giver.script_value()),
            ("taker", self.taker.script_value()),
            ("is_high", reaction.is_high.into()),
            ("knocks_down", reaction.knocks_down.into()),
            (
                "is_sideways",
                (reaction.is_sideways && !reaction.is_straight).into(),
            ),
            ("is_straight", reaction.is_straight.into()),
            ("is_special", reaction.is_special.into()),
            ("is_forced", reaction.is_forced.into()),
            ("across", self.across.into()),
            ("dealt", self.dealt.into()),
            ("is_shot", self.is_shot.into()),
            ("is_low", self.is_low.into()),
            ("is_ally", self.is_ally.into()),
            ("is_guarded", self.is_guarded.into()),
            ("is_harmless", self.is_harmless.into()),
            ("affinity", self.affinity.into()),
            ("scale", self.scale.into()),
            ("heading", self.heading.degrees().into()),
            ("side", self.side.degrees().into()),
            ("x", self.contact.x.into()),
            ("y", self.contact.y.into()),
            ("z", self.contact.z.into()),
        ];
        let map: Map = entries
            .into_iter()
            .map(|(name, value)| (name.into(), value))
            .collect();
        map.into()
    }
}

/// The levels of some conditions, by name.
fn levels(conditions: &BTreeMap<String, i32>) -> Dynamic {
    let levels = conditions.iter();
    let levels: Map = levels
        .map(|(name, &level)| (name.into(), INT::from(level).into()))
        .collect();
    levels.into()
}

fn index(position: usize) -> Dynamic {
    INT::try_from(position).unwrap_or(INT::MAX).into()
}
