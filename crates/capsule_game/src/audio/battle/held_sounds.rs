use std::collections::BTreeMap;

use capsule_content::definition::audio::{HeldSound, SoundName};
use capsule_content::library::ContentLibrary;

use super::SoundPlace;
use super::table_rows::table_rows;

/// Table of the sounds that go on as long as a unit asks for them.
const HELD_SOUNDS: &str = "held_sounds";
/// Ticks a sound goes on after the last one that asks for it.
const RELEASE_TICKS: u32 = 2;
const MILLISECONDS: u64 = 1000;

/// A short sound to play for what a unit holds.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::audio) struct HeldChange {
    /// Who holds it.
    pub(in crate::audio) owner: usize,
    /// How it is heard.
    pub(in crate::audio) place: SoundPlace,
    /// The sound.
    pub(in crate::audio) sound: SoundName,
}

/// The sounds that go on, for each unit.
#[derive(Debug)]
pub(in crate::audio) struct HeldSounds {
    known: BTreeMap<String, HeldSound>,
    /// What goes on, by its owner and its place among what the owner holds.
    holds: BTreeMap<(usize, u32), Hold>,
}

/// A sound that goes on.
#[derive(Debug)]
struct Hold {
    name: String,
    end: SoundName,
    place: SoundPlace,
    /// Ticks before it ends by itself.
    left: u32,
    /// Ticks since it started.
    ticks: u64,
}

impl HeldSounds {
    /// Reads the sounds a unit can hold.
    pub(in crate::audio) fn new(library: &ContentLibrary) -> Self {
        let known = table_rows::<HeldSound>(library, HELD_SOUNDS).into_iter();
        Self {
            known: known.map(|held| (held.name.clone(), held)).collect(),
            holds: BTreeMap::new(),
        }
    }

    /// The sound a name stands for.
    pub(in crate::audio) fn find(&self, name: &str) -> Option<&HeldSound> {
        self.known.get(name)
    }

    /// Starts a sound that goes on again, and gives what starts for it.
    pub(in crate::audio) fn restart(
        &mut self,
        owner: usize,
        name: &str,
        place: SoundPlace,
    ) -> Option<HeldChange> {
        let held = self.known.get(name)?;
        let hold = self.holds.get_mut(&(owner, held.place));
        let hold = hold.filter(|hold| hold.name == name)?;
        hold.place = place;
        hold.ticks = 0;
        Some(HeldChange {
            owner,
            place,
            sound: held.start.clone(),
        })
    }

    /// Goes on with a sound, and gives what starts or ends for it.
    pub(in crate::audio) fn hold(
        &mut self,
        owner: usize,
        name: &str,
        place: SoundPlace,
        tick_rate: u32,
    ) -> Vec<HeldChange> {
        let Some(held) = self.known.get(name) else {
            return Vec::new();
        };
        let key = (owner, held.place);
        let is_same = |hold: &Hold| {
            hold.name == name && hold.ticks * MILLISECONDS < u64::from(held.lasts) * u64::from(tick_rate)
        };
        if let Some(hold) = self.holds.get_mut(&key).filter(|hold| is_same(hold)) {
            hold.left = RELEASE_TICKS;
            return Vec::new();
        }
        let started = Hold {
            name: name.to_owned(),
            end: held.end.clone(),
            place,
            left: RELEASE_TICKS,
            ticks: 0,
        };
        let ended = self.holds.insert(key, started);
        let start = HeldChange {
            owner,
            place,
            sound: held.start.clone(),
        };
        ended
            .map(|hold| hold.end(owner))
            .into_iter()
            .chain([start])
            .collect()
    }

    /// Lets a tick pass, and gives the ends of what nobody asks for any more.
    pub(in crate::audio) fn advance(&mut self) -> Vec<HeldChange> {
        for hold in self.holds.values_mut() {
            hold.ticks += 1;
            hold.left = hold.left.saturating_sub(1);
        }
        let ended = self.holds.extract_if(.., |_, hold| hold.left == 0);
        ended.map(|((owner, _), hold)| hold.end(owner)).collect()
    }

    /// Forgets everything, without any end to hear.
    pub(in crate::audio) fn clear(&mut self) {
        self.holds.clear();
    }
}

impl Hold {
    fn end(self, owner: usize) -> HeldChange {
        HeldChange {
            owner,
            place: self.place,
            sound: self.end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: SoundPlace = SoundPlace {
        volume: 1.0,
        pan: 0.0,
    };
    const RATE: u32 = 60;

    fn sounds() -> HeldSounds {
        let held = |name: &str, start: i64| HeldSound {
            name: name.to_owned(),
            start: SoundName::Number(start),
            end: SoundName::Number(start + 1),
            is_near: false,
            lasts: 100,
            place: 5,
        };
        let known = [held("jets", 40), held("charge", 126)];
        HeldSounds {
            known: known.into_iter().map(|held| (held.name.clone(), held)).collect(),
            holds: BTreeMap::new(),
        }
    }

    fn numbers(changes: &[HeldChange]) -> Vec<&SoundName> {
        changes.iter().map(|change| &change.sound).collect()
    }

    #[test]
    fn a_sound_starts_once_and_ends_when_nobody_asks_for_it() {
        let mut sounds = sounds();
        assert_eq!(
            numbers(&sounds.hold(1, "jets", HERE, RATE)),
            [&SoundName::Number(40)]
        );
        assert!(sounds.advance().is_empty());
        assert!(sounds.hold(1, "jets", HERE, RATE).is_empty());
        assert!(sounds.advance().is_empty());
        assert_eq!(numbers(&sounds.advance()), [&SoundName::Number(41)]);
        assert!(sounds.advance().is_empty());
    }

    #[test]
    fn another_sound_ends_the_one_of_the_same_place() {
        let mut sounds = sounds();
        sounds.hold(1, "jets", HERE, RATE);
        let changes = sounds.hold(1, "charge", HERE, RATE);
        assert_eq!(
            numbers(&changes),
            [&SoundName::Number(41), &SoundName::Number(126)]
        );
        assert_eq!(sounds.hold(2, "charge", HERE, RATE).len(), 1);
    }

    #[test]
    fn only_what_goes_on_starts_again_when_it_is_asked_to() {
        let mut sounds = sounds();
        assert_eq!(sounds.restart(1, "jets", HERE), None);
        sounds.hold(1, "jets", HERE, RATE);
        assert_eq!(sounds.restart(1, "charge", HERE), None);
        assert_eq!(sounds.restart(2, "jets", HERE), None);
        let again = sounds.restart(1, "jets", HERE);
        assert_eq!(again.map(|change| change.sound), Some(SoundName::Number(40)));
        assert!(sounds.hold(1, "jets", HERE, RATE).is_empty());
    }

    #[test]
    fn a_long_sound_starts_again() {
        let mut sounds = sounds();
        let mut starts = 0;
        for _ in 0..13 {
            let changes = sounds.hold(1, "jets", HERE, RATE);
            starts += changes
                .iter()
                .filter(|change| change.sound == SoundName::Number(40))
                .count();
            sounds.advance();
        }
        assert_eq!(starts, 3);
    }
}
