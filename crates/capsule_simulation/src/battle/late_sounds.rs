use super::BattleSound;
use crate::unit::UnitId;

/// Sounds that come some ticks after what causes them.
#[derive(Debug, Default)]
pub(super) struct LateSounds {
    waiting: Vec<LateSound>,
}

#[derive(Debug)]
struct LateSound {
    /// Ticks left.
    ticks: u32,
    sound: BattleSound,
}

impl LateSounds {
    /// Keeps a sound for some ticks.
    pub(super) fn add(&mut self, ticks: u32, sound: BattleSound) {
        self.waiting.push(LateSound { ticks, sound });
    }

    /// Lets a tick pass, and gives the sounds whose moment has come.
    ///
    /// The sounds of a unit that stands still wait with it.
    pub(super) fn advance(&mut self, is_still: impl Fn(UnitId) -> bool) -> Vec<BattleSound> {
        let mut come = Vec::new();
        self.waiting.retain_mut(|late| {
            if late.sound.unit.is_some_and(&is_still) {
                return true;
            }
            late.ticks = late.ticks.saturating_sub(1);
            if late.ticks == 0 {
                come.push(late.sound.clone());
            }
            late.ticks > 0
        });
        come
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::unit::UnitSound;

    fn sound_of(unit: Option<UnitId>) -> BattleSound {
        BattleSound {
            unit,
            position: Some(Vec3::ONE),
            sound: UnitSound::Held("rotor".into()),
        }
    }

    #[test]
    fn a_sound_comes_after_its_ticks() {
        let mut late = LateSounds::default();
        let sound = sound_of(None);
        late.add(3, sound.clone());
        let mut heard = Vec::new();
        for _ in 0..5 {
            heard.push(late.advance(|_| true));
        }
        assert_eq!(heard, [vec![], vec![], vec![sound], vec![], vec![]]);
    }

    #[test]
    fn a_sound_waits_while_its_unit_stands_still() {
        let mut late = LateSounds::default();
        let [first, second] = [0, 1].map(|index| sound_of(Some(UnitId(index))));
        late.add(2, first.clone());
        late.add(2, second.clone());
        let mut heard = Vec::new();
        for tick in 0..4 {
            heard.push(late.advance(|unit| unit == UnitId(0) && tick < 2));
        }
        assert_eq!(heard, [vec![], vec![second], vec![], vec![first]]);
    }
}
