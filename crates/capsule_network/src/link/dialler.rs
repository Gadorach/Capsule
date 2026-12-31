use std::collections::BTreeMap;
use std::time::Duration;

use crate::account::PublicKey;

/// Most players looked for at the same time.
const MOST_CALLS: usize = 8;
/// Time before the first try after somebody has not answered.
const FIRST_REST: Duration = Duration::from_secs(5);
/// Time before a player who has just gone is looked for, who may come back from a computer that does not know their friends.
const GONE_REST: Duration = Duration::from_secs(15);
/// Longest time between two tries, those who come online looking for this computer by themselves.
const LONGEST_REST: Duration = Duration::from_secs(60);

/// Tells when to look for the computers that are not there.
#[derive(Debug, Default)]
pub struct Dialler {
    calls: BTreeMap<PublicKey, Call>,
}

/// How a computer is looked for.
#[derive(Debug, Clone, Copy, Default)]
struct Call {
    /// Whether it is now.
    is_running: bool,
    /// Tries that have failed.
    failed: u32,
    /// When to try again.
    next_at: Duration,
}

impl Dialler {
    /// Those that are to be looked for at a moment, which are taken as being so until they are reached or not.
    pub fn due(
        &mut self,
        sought: &[PublicKey],
        is_urgent: impl Fn(&PublicKey) -> bool,
        now: Duration,
    ) -> Vec<PublicKey> {
        self.calls
            .retain(|peer, call| call.is_running || sought.contains(peer));
        let running = self.calls.values().filter(|call| call.is_running).count();
        let is_due = |peer: &&PublicKey| {
            let call = self.calls.get(peer).copied().unwrap_or_default();
            !call.is_running && (now >= call.next_at || is_urgent(peer))
        };
        let due = sought.iter().filter(is_due).copied();
        let due: Vec<_> = due.take(MOST_CALLS.saturating_sub(running)).collect();
        for peer in &due {
            self.calls.entry(*peer).or_default().is_running = true;
        }
        due
    }

    /// Waits longer each time a computer does not answer.
    pub fn fail(&mut self, peer: PublicKey, now: Duration) {
        let call = self.calls.entry(peer).or_default();
        let rest = FIRST_REST * 2_u32.saturating_pow(call.failed);
        *call = Call {
            is_running: false,
            failed: call.failed.saturating_add(1),
            next_at: now + rest.min(LONGEST_REST),
        };
    }

    /// Leaves in peace a player who has just gone.
    pub fn rest(&mut self, peer: PublicKey, now: Duration) {
        let call = self.calls.entry(peer).or_default();
        call.next_at = now + GONE_REST;
    }

    /// Forgets a computer that is there.
    pub fn reach(&mut self, peer: &PublicKey) {
        self.calls.remove(peer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Duration = Duration::from_secs(100);

    fn peers(count: u8) -> Vec<PublicKey> {
        (0..count)
            .map(|key| PublicKey::new([key; PublicKey::BYTES]))
            .collect()
    }

    fn never(_: &PublicKey) -> bool {
        false
    }

    #[test]
    fn somebody_who_does_not_answer_is_looked_for_less_and_less() {
        let mut dialler = Dialler::default();
        let sought = peers(1);
        assert_eq!(dialler.due(&sought, never, NOW), sought);
        assert!(dialler.due(&sought, never, NOW).is_empty());
        dialler.fail(sought[0], NOW);
        assert!(dialler.due(&sought, never, NOW).is_empty());
        assert_eq!(dialler.due(&sought, |_| true, NOW), sought);
        dialler.fail(sought[0], NOW);
        assert!(dialler.due(&sought, never, NOW + FIRST_REST).is_empty());
        assert_eq!(dialler.due(&sought, never, NOW + FIRST_REST * 2), sought);
        for _ in 0..40 {
            dialler.fail(sought[0], NOW);
        }
        assert_eq!(dialler.due(&sought, never, NOW + LONGEST_REST), sought);
    }

    #[test]
    fn only_some_are_looked_for_at_once() {
        let mut dialler = Dialler::default();
        let sought = peers(20);
        let first = dialler.due(&sought, never, NOW);
        assert_eq!(first, sought[..MOST_CALLS]);
        dialler.reach(&first[0]);
        assert_eq!(
            dialler.due(&sought[1..], never, NOW),
            sought[MOST_CALLS..=MOST_CALLS]
        );
    }

    #[test]
    fn a_player_who_has_gone_is_left_in_peace() {
        let mut dialler = Dialler::default();
        let sought = peers(1);
        dialler.rest(sought[0], NOW);
        // Nobody else is remembered.
        dialler.rest(peers(2)[1], NOW);
        assert!(dialler.due(&sought, never, NOW + FIRST_REST).is_empty());
        assert_eq!(dialler.calls.len(), 1);
        assert_eq!(dialler.due(&sought, never, NOW + GONE_REST), sought);
    }
}
