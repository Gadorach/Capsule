use capsule_content::definition::battle::{WaveAct, WaveSource, WaveStep};
use capsule_content::definition::common::DefinitionId;

/// A list of what comes during a battle, and how far it is.
#[derive(Debug, Clone)]
pub(in crate::battle) struct WaveTrack {
    /// Team the units join.
    pub(in crate::battle) team: usize,
    steps: Vec<WaveStep>,
    /// Units the team has had from the start, which the limits of the steps count even once they are gone.
    first_units: u32,
    /// Position of the next step.
    next: usize,
    /// Ticks before the units of the team are counted.
    delay: u32,
    /// Ticks to wait once there are few enough units.
    wait: u32,
}

/// What the steps of a team wait for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::battle) struct WaveMoment {
    /// Whether someone whose face appears is speaking.
    pub(in crate::battle) is_spoken: bool,
    /// Ordinary units of the waves the team has in the battle.
    pub(in crate::battle) units: u32,
    /// Special ones.
    pub(in crate::battle) special: u32,
}

impl WaveTrack {
    /// A list at its beginning.
    pub(in crate::battle) fn new(team: usize, first_units: u32, steps: Vec<WaveStep>) -> Self {
        let mut track = Self {
            team,
            steps,
            first_units,
            next: 0,
            delay: 0,
            wait: 0,
        };
        track.go_to(0);
        track
    }

    /// Number of steps.
    pub(in crate::battle) const fn length(&self) -> usize {
        self.steps.len()
    }

    pub(in crate::battle) fn upcoming(&self) -> impl Iterator<Item = &DefinitionId> {
        self.steps.iter().skip(self.next).filter_map(|step| {
            if let WaveAct::Send(unit) = &step.act
                && let WaveSource::Borg(id) = &unit.source
            {
                return Some(id);
            }
            None
        })
    }

    /// Lets a tick pass.
    pub(in crate::battle) fn advance(&mut self, moment: WaveMoment) {
        if self.delay > 0 {
            self.delay -= 1;
        } else if self.wait > 0 && self.can_happen(moment) {
            self.wait -= 1;
        }
    }

    /// The next step, if it can happen now.
    pub(in crate::battle) fn ready(&self, moment: WaveMoment) -> Option<&WaveAct> {
        let is_ready = self.delay == 0 && self.wait == 0 && self.can_happen(moment);
        self.steps
            .get(self.next)
            .filter(|_| is_ready)
            .map(|step| &step.act)
    }

    /// Goes to the step after the one that has just happened.
    pub(in crate::battle) fn follow(&mut self) {
        self.go_to(self.next + 1);
        if let Some(WaveAct::Repeat { steps }) = self.steps.get(self.next).map(|step| &step.act) {
            // A list that would come back to the same step would never end.
            let back = self.next.saturating_sub(*steps);
            self.go_to(if *steps == 0 { self.steps.len() } else { back });
        }
    }

    /// Whether there is room for the next step, and nobody it would interrupt.
    fn can_happen(&self, moment: WaveMoment) -> bool {
        let units = moment.units + self.first_units;
        self.steps.get(self.next).is_some_and(|step| {
            let waits = matches!(step.act, WaveAct::Speak { waits: true, .. });
            let has_room = units <= step.most_units && moment.special <= step.most_special;
            has_room && !(waits && moment.is_spoken)
        })
    }

    fn go_to(&mut self, position: usize) {
        self.next = position;
        let step = self.steps.get(position);
        self.delay = step.map_or(0, |step| step.delay);
        self.wait = step.map_or(0, |step| step.wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(delay: u32, wait: u32, most_units: u32, act: WaveAct) -> WaveStep {
        WaveStep {
            delay,
            wait,
            most_units,
            most_special: 0,
            act,
        }
    }

    fn crowded() -> WaveMoment {
        WaveMoment {
            units: 1,
            ..WaveMoment::default()
        }
    }

    #[test]
    fn words_wait_for_the_end_of_the_previous_ones() {
        let speak = |waits| WaveAct::Speak {
            commander: "commander_00".parse().expect("a valid name"),
            text: 1,
            shows_face: true,
            waits,
        };
        let spoken = WaveMoment {
            is_spoken: true,
            ..WaveMoment::default()
        };
        let track = |waits| WaveTrack::new(1, 0, vec![step(0, 0, 0, speak(waits))]);
        assert_eq!(track(false).ready(spoken), Some(&speak(false)));
        assert_eq!(track(true).ready(spoken), None);
        assert_eq!(track(true).ready(WaveMoment::default()), Some(&speak(true)));
    }

    #[test]
    fn a_step_waits_for_its_delays_and_for_room() {
        let mut track = WaveTrack::new(1, 0, vec![step(2, 1, 0, WaveAct::Nothing)]);
        for _ in 0..5 {
            assert_eq!(track.ready(crowded()), None);
            track.advance(crowded());
        }
        assert_eq!(track.ready(WaveMoment::default()), None);
        track.advance(WaveMoment::default());
        assert_eq!(track.ready(WaveMoment::default()), Some(&WaveAct::Nothing));
        track.follow();
        assert_eq!(track.ready(WaveMoment::default()), None);
    }

    #[test]
    fn the_first_units_take_the_room_of_the_others() {
        let track = WaveTrack::new(1, 1, vec![step(0, 0, 1, WaveAct::Nothing)]);
        assert_eq!(track.ready(WaveMoment::default()), Some(&WaveAct::Nothing));
        assert_eq!(track.ready(crowded()), None);
    }

    #[test]
    fn a_list_can_start_again() {
        let music = |number| step(0, 0, 0, WaveAct::Music { number });
        let mut track = WaveTrack::new(
            0,
            0,
            vec![
                music(1),
                music(2),
                music(3),
                step(0, 0, 0, WaveAct::Repeat { steps: 2 }),
            ],
        );
        let mut heard = Vec::new();
        for _ in 0..6 {
            if let Some(WaveAct::Music { number }) = track.ready(WaveMoment::default()) {
                heard.push(*number);
            }
            track.follow();
        }
        assert_eq!(heard, [1, 2, 3, 2, 3, 2]);
    }
}
