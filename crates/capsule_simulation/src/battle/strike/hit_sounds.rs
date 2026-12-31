use std::collections::BTreeMap;

use capsule_content::definition::audio::{BattleSoundRules, SoundName};
use capsule_content::definition::borg::combat::StrikeDefinition;

use crate::unit::Struck;

/// Which sound each hit makes, those on the same thing taking turns.
#[derive(Debug, Default)]
pub(in crate::battle) struct HitSounds {
    victims: BTreeMap<Struck, Victim>,
}

/// What has been heard of the hits on something.
#[derive(Debug, Default)]
struct Victim {
    /// Ticks before another hit can be heard.
    rest: u32,
    /// Hits heard for each list of sounds, by its first one.
    counts: BTreeMap<SoundName, usize>,
}

impl HitSounds {
    /// Lets a tick pass.
    pub(in crate::battle) fn advance(&mut self) {
        for victim in self.victims.values_mut() {
            victim.rest = victim.rest.saturating_sub(1);
        }
    }

    /// The sound of something that guards what is behind it, unless the previous one is too recent.
    pub(in crate::battle) fn guard(&mut self, rules: &BattleSoundRules, struck: Struck) -> Option<SoundName> {
        let victim = self.victims.entry(struck).or_default();
        if victim.rest > 0 {
            return None;
        }
        victim.rest = rules.hit_ticks;
        rules.guard.clone()
    }

    /// The sound of a strike on something of some size, unless the previous one is too recent.
    pub(in crate::battle) fn choose(
        &mut self,
        rules: &BattleSoundRules,
        strike: &StrikeDefinition,
        (struck, size): (Struck, f32),
    ) -> Option<SoundName> {
        let sizes = &strike.sounds;
        let larger = rules.hit_sizes.iter().filter(|limit| size > **limit).count();
        let sounds = sizes.get(larger).or_else(|| sizes.last())?;
        let first = sounds.first()?;
        let victim = self.victims.entry(struck).or_default();
        if victim.rest > 0 {
            return None;
        }
        victim.rest = rules.hit_ticks;
        let count = victim.counts.entry(first.clone()).or_default();
        let turn = *count % sounds.len();
        *count += 1;
        sounds.get(turn).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::UnitId;

    const UNIT: Struck = Struck::Unit(UnitId(1));

    fn strike(sounds: &[[i64; 2]]) -> StrikeDefinition {
        let sounds = sounds.iter().map(|turns| turns.map(SoundName::Number).to_vec());
        StrikeDefinition {
            sounds: sounds.collect(),
            ..StrikeDefinition::default()
        }
    }

    fn rules() -> BattleSoundRules {
        BattleSoundRules {
            hit_sizes: vec![1.5, 2.5],
            hit_ticks: 2,
            guard: Some(SoundName::Number(38)),
            ..BattleSoundRules::default()
        }
    }

    #[test]
    fn two_hits_in_a_row_are_heard_after_a_while_and_in_turn() {
        let mut sounds = HitSounds::default();
        let strike = strike(&[[48, 49]]);
        let mut heard = Vec::new();
        for _ in 0..5 {
            sounds.advance();
            heard.push(sounds.choose(&rules(), &strike, (UNIT, 1.0)));
        }
        let number = |number| Some(SoundName::Number(number));
        assert_eq!(heard, [number(48), None, number(49), None, number(48)]);
    }

    #[test]
    fn a_large_unit_is_heard_otherwise() {
        let strike = strike(&[[1, 2], [3, 4], [5, 6]]);
        let heard = |size| HitSounds::default().choose(&rules(), &strike, (UNIT, size));
        assert_eq!(heard(1.5), Some(SoundName::Number(1)));
        assert_eq!(heard(2.0), Some(SoundName::Number(3)));
        assert_eq!(heard(9.0), Some(SoundName::Number(5)));
    }

    #[test]
    fn a_silent_hit_lets_the_next_one_be_heard() {
        let mut sounds = HitSounds::default();
        assert_eq!(sounds.choose(&rules(), &strike(&[]), (UNIT, 1.0)), None);
        let heard = sounds.choose(&rules(), &strike(&[[48, 49]]), (UNIT, 1.0));
        assert!(heard.is_some());
    }

    #[test]
    fn each_thing_is_heard_for_itself() {
        let mut sounds = HitSounds::default();
        assert!(sounds.guard(&rules(), Struck::Thing(3)).is_some());
        assert_eq!(sounds.guard(&rules(), Struck::Thing(3)), None);
        assert!(sounds.guard(&rules(), Struck::Thing(4)).is_some());
        assert!(
            sounds
                .choose(&rules(), &strike(&[[48, 49]]), (UNIT, 1.0))
                .is_some()
        );
    }
}
