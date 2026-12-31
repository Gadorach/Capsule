use capsule_content::definition::ShowStep;
use capsule_content::definition::audio::SoundName;
use capsule_content::definition::borg::sequence::CameraCue;

use super::standstill::{BurstShow, Standstill};
use crate::battle::{Battle, BattleEvent, BattleSound};
use crate::unit::{CameraRequest, UnitId};

impl Battle {
    /// Whether nothing moves for now, except units that show what they do.
    #[must_use]
    pub const fn stands_still(&self) -> bool {
        self.standstill.is_some()
    }

    /// The team that shows something while nothing else moves.
    #[must_use]
    pub fn shown_team(&self) -> Option<usize> {
        match self.standstill.as_ref()? {
            Standstill::Fusion([unit, _]) => Some(self.units[unit.0].state().team),
            Standstill::Burst(show) => Some(show.team),
        }
    }

    /// Makes only two units move until they are one and have shown it.
    pub(in crate::battle) fn show_fusion(&mut self, units: [usize; 2]) {
        self.next_standstills
            .push_back(Standstill::Fusion(units.map(UnitId)));
    }

    /// Makes nobody move until a team has shown its burst.
    pub(in crate::battle) fn show_burst(&mut self, team: usize) {
        let mut members = self.units.iter().filter(|unit| unit.state().team == team);
        let has_player = members.any(|unit| unit.spawn().mind.is_none());
        let steps = self.rules.definition.burst.show.iter();
        let steps: Vec<_> = steps
            .filter(|step| has_player || !step.needs_player)
            .cloned()
            .collect();
        if !steps.is_empty() {
            self.next_standstills
                .push_back(Standstill::Burst(BurstShow::new(team, steps)));
        }
    }

    /// Tells each unit whether the others have stood still for it until now.
    pub(in crate::battle) fn note_who_is_waited_for(&mut self) {
        for index in 0..self.units.len() {
            let is_waited_for = self.is_waited_for(UnitId(index));
            self.units[index].learn_wait(is_waited_for);
        }
    }

    /// Whether the others stand still while a unit shows something, or because it has stopped the time.
    fn is_waited_for(&self, unit: UnitId) -> bool {
        match &self.standstill {
            Some(Standstill::Fusion(units)) => units.contains(&unit),
            Some(Standstill::Burst(show)) => {
                let state = self.units[unit.0].state();
                state.team == show.team && state.is_bursting
            }
            None => self.time_is_stopped() && !self.is_stopped(unit),
        }
    }

    /// Starts and ends what makes the battle stand still, one at a time.
    pub(in crate::battle) fn follow_standstill(&mut self) {
        if self.outcome.is_some() {
            self.next_standstills.clear();
            self.standstill = None;
        } else if self.standstill.is_none() {
            self.standstill = self.next_standstills.pop_front();
            if let Some(Standstill::Fusion(_)) = self.standstill {
                let fusion = &self.rules.definition.fusion;
                let fade = fusion.light_fade.clone();
                self.events
                    .extend(fade.map(|fade| BattleEvent::LightsFaded { fade }));
                self.hear_everywhere(fusion.sound.clone());
            }
        } else if self
            .standstill
            .as_ref()
            .is_some_and(|standstill| self.is_over(standstill))
        {
            self.standstill = None;
        }
        for index in 0..self.units.len() {
            let unit = UnitId(index);
            self.units[index].is_still = match &self.standstill {
                Some(standstill) => !standstill.lets_move(unit),
                None => self.is_stopped(unit),
            };
        }
        if let Some(Standstill::Burst(show)) = &mut self.standstill {
            let team = show.team;
            for step in show.advance() {
                self.show_step(team, step);
            }
        }
    }

    /// Whether everything has been shown.
    fn is_over(&self, standstill: &Standstill) -> bool {
        let showing = &self.rules.definition.fusion.showing;
        match standstill {
            Standstill::Fusion(units) => !self.fusions.iter().any(|fusion| {
                let members = fusion.members.each_ref().map(|member| UnitId(member.unit));
                let driver = fusion.driver.map(|driver| self.units[members[driver].0].state());
                members == *units && driver.is_none_or(|driver| driver.is_doing(showing))
            }),
            Standstill::Burst(show) => show.is_over(),
        }
    }

    fn show_step(&mut self, team: usize, step: ShowStep) {
        self.hear_everywhere(step.sound);
        for unit in &mut self.units {
            if unit.state().team == team && unit.state().is_bursting {
                unit.ask_effects(step.effects.iter().map(|effect| effect.as_str().into()));
            }
        }
        let Some(shots) = step.camera else {
            return;
        };
        for (index, unit) in self.units.iter().enumerate() {
            if unit.state().team == team && !unit.state().is_gone {
                let cue = CameraCue {
                    shots: shots.clone(),
                    ticks: None,
                };
                self.events.push(BattleEvent::CameraAsked {
                    unit: UnitId(index),
                    request: CameraRequest::Shots { cue, restarts: true },
                });
            }
        }
    }

    /// Makes a sound that is as loud everywhere.
    fn hear_everywhere(&mut self, sound: Option<SoundName>) {
        self.sounds.extend(sound.map(BattleSound::everywhere));
    }
}
