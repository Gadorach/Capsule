use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::borg::combat::{StrikeDefinition, SwingHit, SwingShell, SwingSolid};
use rhai::ImmutableString;

use super::strike_waits::StrikeWaits;
use super::swing_times::SwingTimes;
use super::{Struck, SwingClock, SwingParts, UnitId};

/// A swing that strikes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSwing {
    /// Name of the swing in the borg.
    pub name: ImmutableString,
    /// Where each of its hits is.
    hits: SwingTimes,
    /// Where each of the volumes it can be struck on is.
    shells: SwingTimes,
    /// Where each of its solid volumes is.
    solids: SwingTimes,
    /// When it strikes anew.
    waits: StrikeWaits,
    /// What it has hit since it has struck anew, and cannot hit again until it does.
    struck: BTreeSet<Struck>,
    /// Units that something it has hit since then covers.
    covered: BTreeSet<UnitId>,
    /// Units it touches, and the ticks this lasts, or `None` for as long as it strikes.
    touched: BTreeMap<UnitId, Option<u32>>,
    /// Every unit it has hit.
    reached: BTreeSet<UnitId>,
    /// What it was aimed at when it has started to strike.
    aimed: Option<UnitId>,
    /// Whether it has started to strike.
    has_started: bool,
    /// Whether it has hit a unit in this tick.
    touches: bool,
    /// Whether it has hit a unit in the last tick.
    has_just_touched: bool,
    /// How many swings of the battle have started before it, once the battle has seen it.
    rank: Option<u64>,
}

impl ActiveSwing {
    /// A swing that starts.
    pub(crate) fn new(name: ImmutableString) -> Self {
        Self {
            name,
            hits: SwingTimes::default(),
            shells: SwingTimes::default(),
            solids: SwingTimes::default(),
            waits: StrikeWaits::default(),
            struck: BTreeSet::new(),
            covered: BTreeSet::new(),
            touched: BTreeMap::new(),
            reached: BTreeSet::new(),
            aimed: None,
            has_started: false,
            touches: false,
            has_just_touched: false,
            rank: None,
        }
    }

    /// Takes the next rank of the battle, unless it already has one.
    pub(crate) fn take_rank(&mut self, next: &mut u64) {
        if self.rank.is_none() {
            self.rank = Some(*next);
            *next += 1;
        }
    }

    /// How many swings of the battle have started before it, once the battle has seen it.
    pub(crate) const fn rank(&self) -> Option<u64> {
        self.rank
    }

    /// Starts and ends its parts, which are the ones of the swing in the borg.
    pub(crate) fn follow(&mut self, parts: SwingParts, clock: SwingClock) {
        self.hits.follow(parts.hits.iter().map(|hit| hit.span), clock);
        self.shells
            .follow(parts.shells.iter().map(|shell| shell.hit.span), clock);
        self.solids
            .follow(parts.solids.iter().map(|solid| solid.span), clock);
    }

    /// Ends the parts timed with a sequence that is over.
    pub(crate) fn leave_sequence(&mut self, parts: SwingParts) {
        self.hits.leave_sequence(parts.hits.iter().map(|hit| hit.span));
        self.shells
            .leave_sequence(parts.shells.iter().map(|shell| shell.hit.span));
        self.solids
            .leave_sequence(parts.solids.iter().map(|solid| solid.span));
    }

    /// The hits that strike, and whether they have just started.
    pub(crate) fn striking<'a>(&self, parts: SwingParts<'a>) -> impl Iterator<Item = (&'a SwingHit, bool)> {
        self.hits.standing(parts.hits)
    }

    /// The volumes it can be struck on for now.
    pub(crate) fn shells<'a>(&self, parts: SwingParts<'a>) -> impl Iterator<Item = &'a SwingShell> {
        self.shells.standing(parts.shells).map(|(shell, _)| shell)
    }

    /// The solid volumes it has for now.
    pub(crate) fn solids<'a>(&self, parts: SwingParts<'a>) -> impl Iterator<Item = &'a SwingSolid> {
        self.solids.standing(parts.solids).map(|(solid, _)| solid)
    }

    /// Lets one tick pass for what it touches.
    pub(crate) fn forget(&mut self) {
        self.has_just_touched = std::mem::take(&mut self.touches);
        self.touched.retain(|_, ticks| is_left(ticks));
    }

    /// Lets one tick pass for what it strikes with, and strikes anew when it is time to.
    ///
    /// A unit that a hit holds does not wait: its swing goes on hitting what it is in.
    pub(crate) fn go_on(&mut self, parts: SwingParts, strikes: &BTreeMap<String, StrikeDefinition>) {
        let repeats = |hit: &SwingHit| strikes.get(&hit.strike).and_then(|strike| strike.repeat_ticks);
        if self
            .waits
            .pass(self.hits.are_there(), parts.hits.iter().map(repeats))
        {
            self.renew();
        }
    }

    /// Tells once that it starts to strike, and remembers what it is aimed at then.
    pub(crate) fn take_start(&mut self, aimed: Option<UnitId>) -> Option<()> {
        if self.has_started || !self.hits.has_started() {
            return None;
        }
        self.has_started = true;
        self.aimed = aimed;
        Some(())
    }

    /// What it was aimed at when it has started to strike.
    pub(crate) const fn aimed(&self) -> Option<UnitId> {
        self.aimed
    }

    /// Remembers a unit for good, and tells whether it is the first time.
    pub(crate) fn reach(&mut self, unit: UnitId) -> bool {
        self.reached.insert(unit)
    }

    /// Lets it hit again what it has hit.
    pub(crate) fn renew(&mut self) {
        self.struck.clear();
        self.covered.clear();
    }

    /// Whether it has hit a unit in the last tick.
    pub(crate) const fn has_just_touched(&self) -> bool {
        self.has_just_touched
    }

    /// Whether it touches a unit.
    pub(crate) fn has_touched(&self) -> bool {
        !self.touched.is_empty()
    }

    /// Whether it can hit something.
    pub(crate) fn can_hit(&self, struck: Struck) -> bool {
        let is_covered = matches!(struck, Struck::Unit(unit) if self.covered.contains(&unit));
        !is_covered && !self.struck.contains(&struck)
    }

    /// Remembers a hit, a unit being touched for the ticks after which the hit repeats.
    pub(crate) fn touch(&mut self, struck: Struck, repeat_ticks: Option<u32>) {
        self.struck.insert(struck);
        if let Struck::Unit(unit) = struck {
            self.touched.insert(unit, repeat_ticks);
            self.touches = true;
        }
    }

    /// Remembers that something it has hit covers a unit.
    pub(crate) fn cover(&mut self, unit: UnitId) {
        self.covered.insert(unit);
    }
}

/// Lets a tick of a wait pass, and tells whether some of it is left.
fn is_left(ticks: &mut Option<u32>) -> bool {
    if let Some(ticks) = ticks {
        *ticks = ticks.saturating_sub(1);
    }
    *ticks != Some(0)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::{Shape, SwingSpan, Volume};

    use super::*;

    fn hit(starts_at: u32, ends_at: Option<u32>) -> SwingHit {
        SwingHit {
            strike: "strike".to_string(),
            volume: Volume {
                joint: None,
                centre: [0.0; 3],
                shape: Shape::Sphere { radius: 1.0 },
            },
            span: SwingSpan {
                starts_at,
                ends_at,
                ..SwingSpan::default()
            },
            strikes_only_units: false,
        }
    }

    const fn parts(hits: &[SwingHit]) -> SwingParts<'_> {
        SwingParts {
            hits,
            shells: &[],
            solids: &[],
        }
    }

    #[test]
    fn a_swing_keeps_the_rank_it_has_taken_first() {
        let mut next = 0;
        let mut swings = [
            ActiveSwing::new("first".into()),
            ActiveSwing::new("second".into()),
        ];
        for _ in 0..2 {
            for swing in &mut swings {
                swing.take_rank(&mut next);
            }
        }
        assert_eq!(swings.each_ref().map(ActiveSwing::rank), [Some(0), Some(1)]);
        assert_eq!(next, 2);
    }

    /// What strikes at each moment: `+` when it starts, `-` when it goes on.
    fn played(hits: &[SwingHit], clocks: impl IntoIterator<Item = SwingClock>) -> String {
        let mut swing = ActiveSwing::new("slash".into());
        clocks
            .into_iter()
            .map(|clock| {
                swing.follow(parts(hits), clock);
                match swing.striking(parts(hits)).next() {
                    Some((_, true)) => '+',
                    Some((_, false)) => '-',
                    None => '.',
                }
            })
            .collect()
    }

    #[test]
    fn a_hit_follows_the_frames_of_the_clip() {
        let hits = [hit(2, Some(4))];
        assert_eq!(played(&hits, (0..7).map(SwingClock::Frames)), "..+--..");
        // It lasts while the clip waits, and does not start again when the clip does.
        assert_eq!(played(&hits, [2, 2, 2, 5, 3].map(SwingClock::Frames)), "+--..");
    }

    #[test]
    fn a_hit_of_a_projectile_lasts_its_ticks() {
        let hits = [hit(2, Some(3))];
        assert_eq!(played(&hits, (0..7).map(SwingClock::Ticks)), "..+--..");
        assert_eq!(played(&[hit(0, None)], (0..3).map(SwingClock::Ticks)), "+--");
    }

    #[test]
    fn only_the_hits_that_stay_outlive_their_sequence() {
        let mut hits = [hit(0, Some(9)), hit(0, None), hit(0, None)];
        hits[2].span.leaves_with_sequence = true;
        let mut swing = ActiveSwing::new("slash".into());
        swing.follow(parts(&hits), SwingClock::Frames(0));
        assert_eq!(swing.striking(parts(&hits)).count(), 3);
        swing.leave_sequence(parts(&hits));
        assert_eq!(swing.striking(parts(&hits)).count(), 1);
    }

    #[test]
    fn a_swing_starts_once_and_reaches_each_unit_once() {
        let hits = [hit(1, None)];
        let (aimed, other) = (Some(UnitId(3)), UnitId(4));
        let mut swing = ActiveSwing::new("slash".into());
        swing.follow(parts(&hits), SwingClock::Ticks(0));
        assert_eq!(swing.take_start(aimed), None);
        swing.follow(parts(&hits), SwingClock::Ticks(1));
        assert_eq!(swing.take_start(aimed), Some(()));
        assert_eq!(swing.take_start(None), None);
        assert_eq!(swing.aimed(), aimed);
        assert!(swing.reach(other) && !swing.reach(other));
    }

    #[test]
    fn a_shell_lasts_its_time_and_strikes_nothing() {
        let shells = [SwingShell {
            hit: hit(1, Some(2)),
            guards: true,
            is_target: false,
            is_passed_over: false,
            is_untouchable: false,
        }];
        let parts = SwingParts {
            hits: &[],
            shells: &shells,
            solids: &[],
        };
        let mut swing = ActiveSwing::new("guard".into());
        let mut there = Vec::new();
        for tick in 0..4 {
            swing.follow(parts, SwingClock::Ticks(tick));
            there.push(swing.shells(parts).count());
        }
        assert_eq!(there, [0, 1, 1, 0]);
        assert_eq!(swing.take_start(None), None);
    }

    #[test]
    fn what_covers_a_unit_is_not_a_unit() {
        let mut swing = ActiveSwing::new("slash".into());
        let unit = UnitId(2);
        swing.touch(Struck::Thing(7), None);
        swing.cover(unit);
        swing.forget();
        assert!(!swing.has_just_touched() && !swing.has_touched());
        assert!(!swing.can_hit(Struck::Thing(7)) && !swing.can_hit(Struck::Unit(unit)));
        swing.renew();
        assert!(swing.can_hit(Struck::Thing(7)) && swing.can_hit(Struck::Unit(unit)));
    }

    #[test]
    fn a_swing_hits_a_unit_again_each_time_it_strikes_anew() {
        let hits = [hit(0, None)];
        let strikes = BTreeMap::from([(
            "strike".to_string(),
            StrikeDefinition {
                repeat_ticks: Some(3),
                ..StrikeDefinition::default()
            },
        )]);
        let mut swing = ActiveSwing::new("slash".into());
        let unit = Struck::Unit(UnitId(0));
        let mut can_hit = Vec::new();
        for tick in 0..7 {
            swing.follow(parts(&hits), SwingClock::Ticks(tick));
            swing.go_on(parts(&hits), &strikes);
            can_hit.push(swing.can_hit(unit));
            // The time runs whether it has hit or not.
            if tick == 1 || tick == 4 {
                swing.touch(unit, Some(3));
            }
            swing.forget();
        }
        assert_eq!(can_hit, [true, true, false, true, true, false, true]);
    }

    #[test]
    fn a_unit_is_touched_for_the_ticks_of_the_hit() {
        let mut swing = ActiveSwing::new("slash".into());
        swing.touch(Struck::Unit(UnitId(0)), Some(3));
        let touched: Vec<_> = (0..3).map(|_| (swing.forget(), swing.has_touched()).1).collect();
        assert_eq!(touched, [true, true, false]);
        swing.touch(Struck::Unit(UnitId(0)), None);
        swing.renew();
        swing.forget();
        assert!(swing.has_touched());
    }
}
