use std::time::Duration;

use super::HostedParty;
use crate::account::PublicKey;

/// Shortest time between two times the others are told how far somebody is, once they know it.
const TRIP_TIME: Duration = Duration::from_secs(5);
/// Fewest milliseconds that are worth telling.
const LEAST_CHANGE: u16 = 10;

impl HostedParty {
    /// Remembers how far everybody is, `round_trip` telling how long a message takes to go to a player and back once it is known.
    pub fn follow_trips(&mut self, now: Duration, round_trip: impl Fn(&PublicKey) -> Option<Duration>) {
        let told_at = self.trips_told_at;
        let is_time = told_at.is_none_or(|told_at| now.saturating_sub(told_at) >= TRIP_TIME);
        for guest in &mut self.guests {
            let Some(trip) = round_trip(&guest.id).map(milliseconds) else {
                continue;
            };
            let is_new = match guest.trip {
                Some(told) => is_time && told.abs_diff(trip) >= LEAST_CHANGE,
                None => true,
            };
            if is_new {
                guest.trip = Some(trip);
                self.trips_told_at = Some(now);
                self.is_stale = true;
            }
        }
    }
}

/// The nearest number of milliseconds.
fn milliseconds(time: Duration) -> u16 {
    let half = Duration::from_millis(1) / 2;
    u16::try_from((time + half).as_millis()).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trip_is_the_nearest_number_of_milliseconds() {
        let trip = |microseconds| milliseconds(Duration::from_micros(microseconds));
        assert_eq!([0, 499, 500, 41_700].map(trip), [0, 0, 1, 42]);
        assert_eq!(milliseconds(Duration::from_secs(100)), u16::MAX);
    }
}
