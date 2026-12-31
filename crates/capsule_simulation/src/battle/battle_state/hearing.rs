use super::Battle;
use crate::battle::strike::FoundHit;
use crate::battle::{BattleEvent, BattleSound};
use crate::unit::{UnitId, UnitSound};

/// What is heard of a battle.
impl Battle {
    /// Lets an obstacle that breaks be heard.
    pub(super) fn hear_break(&mut self, index: usize) {
        let sound = self.rules.definition.sounds.obstacle.clone();
        let sound = sound
            .zip(self.obstacles.get(index))
            .map(|(sound, obstacle)| BattleSound {
                unit: None,
                position: Some(obstacle.position()),
                sound: UnitSound::Played {
                    sound,
                    is_near: false,
                },
            });
        self.sounds.extend(sound);
    }

    pub(super) fn hear_hit(&mut self, hit: &FoundHit) {
        // A shot goes through a field in silence, like what makes no spark.
        if hit.spark().is_none() {
            return;
        }
        let sounds = &self.rules.definition.sounds;
        let sound = if hit.report.is_guarded || hit.report.is_withstood {
            self.hit_sounds.guard(sounds, hit.struck)
        } else {
            let struck = (hit.struck, hit.size);
            self.hit_sounds.choose(sounds, &hit.report.strike, struck)
        };
        self.sounds.extend(sound.map(|sound| BattleSound {
            unit: hit.report.victim,
            position: Some(hit.report.contact),
            sound: UnitSound::Played {
                sound,
                is_near: false,
            },
        }));
    }

    /// Gathers what is heard, a silenced unit saying nothing.
    pub(super) fn hear_units(&mut self) {
        for (index, (unit, slot)) in self.units.iter_mut().zip(&self.slots).enumerate() {
            let sounds = unit.take_sounds().into_iter();
            let is_said = |sound: &UnitSound| matches!(sound, UnitSound::Said(_) | UnitSound::Words(_));
            let sounds = sounds.filter(|sound| !slot.is_silent || !is_said(sound));
            let rumble = unit.take_rumble().map(|pattern| BattleEvent::Rumbled {
                unit: UnitId(index),
                pattern,
            });
            self.events.extend(rumble);
            self.events
                .extend(unit.take_music().map(BattleEvent::MusicCalled));
            let request = unit
                .take_camera_request()
                .map(|request| BattleEvent::CameraAsked {
                    unit: UnitId(index),
                    request,
                });
            self.events.extend(request);
            let position = Some(unit.state().position);
            self.sounds.extend(sounds.map(|sound| BattleSound {
                unit: Some(UnitId(index)),
                position,
                sound,
            }));
        }
    }

    /// Gathers what the things the units have shot are heard doing.
    pub(super) fn hear_projectiles(&mut self) {
        for projectile in &mut self.projectiles {
            let unit = Some(projectile.owner);
            let sounds = projectile.take_sounds().into_iter();
            self.sounds.extend(sounds.map(|(sound, place)| BattleSound {
                unit,
                position: Some(place),
                sound,
            }));
        }
    }
}
