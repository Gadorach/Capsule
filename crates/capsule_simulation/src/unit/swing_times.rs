use capsule_content::definition::borg::combat::SwingSpan;

use super::SwingClock;
use super::hit_phase::HitPhase;

/// Where each of some volumes of a swing is in its time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct SwingTimes(Vec<HitPhase>);

impl SwingTimes {
    /// Starts and ends the volumes.
    pub(super) fn follow(&mut self, spans: impl ExactSizeIterator<Item = SwingSpan>, clock: SwingClock) {
        self.0.resize(spans.len(), HitPhase::Waiting);
        for (phase, span) in self.0.iter_mut().zip(spans) {
            *phase = match *phase {
                HitPhase::Waiting if clock.starts(span) => HitPhase::Starting,
                HitPhase::Starting | HitPhase::Striking if clock.ends(span) => HitPhase::Over,
                HitPhase::Starting => HitPhase::Striking,
                phase => phase,
            };
        }
    }

    /// Ends the volumes timed with a sequence that is over.
    pub(super) fn leave_sequence(&mut self, spans: impl ExactSizeIterator<Item = SwingSpan>) {
        self.0.resize(spans.len(), HitPhase::Waiting);
        for (phase, span) in self.0.iter_mut().zip(spans) {
            if span.ends_at.is_some() || span.leaves_with_sequence {
                *phase = HitPhase::Over;
            }
        }
    }

    /// The volumes that are there, and whether they have just appeared.
    pub(super) fn standing<'a, T>(&self, volumes: &'a [T]) -> impl Iterator<Item = (&'a T, bool)> {
        self.0
            .iter()
            .zip(volumes)
            .filter_map(|(phase, volume)| match phase {
                HitPhase::Starting => Some((volume, true)),
                HitPhase::Striking => Some((volume, false)),
                HitPhase::Waiting | HitPhase::Over => None,
            })
    }

    /// Whether each of the volumes is there.
    pub(super) fn are_there(&self) -> impl ExactSizeIterator<Item = bool> {
        let is_there = |phase: &HitPhase| matches!(phase, HitPhase::Starting | HitPhase::Striking);
        self.0.iter().map(is_there)
    }

    /// Whether one of the volumes is there.
    pub(super) fn has_started(&self) -> bool {
        self.are_there().any(|is_there| is_there)
    }
}
