use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::borg::combat::StrikeDefinition;
use glam::Vec3;

use super::strikable::{NEUTRAL_SCALE, StrikablePart};
use super::{FoundHit, Strikable, StrikeSource, Striker, StrikerVolume};
use crate::angle::Heading;
use crate::arena::StandingDecor;
use crate::battle::{BattleRules, BattleUnit, Obstacle, Projectile, TeamState, UnitThreads};
use crate::unit::{CarrierId, HitReport, HitSide, Struck, UnitId};

/// Angle between the direction of a push and the place it comes from.
const HALF_TURN: f32 = 180.0;
/// Damage multiplier of borgs without a known affinity.
const NEUTRAL: f32 = 1.0;

/// Looks for what is struck in a tick.
pub(in crate::battle) struct HitSearch<'a> {
    rules: &'a BattleRules,
    teams: &'a BTreeMap<usize, TeamState>,
    units: &'a [BattleUnit],
    projectiles: &'a [Projectile],
    obstacles: &'a [Obstacle],
    decor: &'a [StandingDecor],
    /// Everything that can be struck, the decor only when something reaches it.
    strikables: Vec<Strikable>,
}

/// Something that strikes, and what it has struck since the start of the tick.
struct Attempt<'a> {
    source: StrikeSource,
    striker: Striker<'a>,
    // Guard and body passes use the exact same swept volumes.
    hits: Vec<(&'a StrikeDefinition, StrikerVolume)>,
    struck: BTreeSet<Struck>,
    /// Distance to what has stopped it, if anything has.
    stopped_at: Option<f32>,
}

impl Attempt<'_> {
    /// Whether one of its hits touches the decor of the stage.
    fn reaches_decor(&self) -> bool {
        self.hits.iter().any(|(strike, _)| strike.reaches_decor)
    }
}

/// Something that a hit touches.
struct Touch<'a> {
    strikable: &'a Strikable,
    /// Part of it that is touched.
    part: &'a StrikablePart,
    contact: Vec3,
    /// Centre of the part that is touched.
    centre: Vec3,
    /// Distance it is touched at.
    distance: f32,
}

impl Touch<'_> {
    /// Whether the middle of what is touched is nearer to a place than the one of something else.
    fn nearer(&self, other: &Self, place: Vec3) -> Ordering {
        let [distance, other_distance] = [self, other].map(|touch| touch.centre.distance_squared(place));
        distance.total_cmp(&other_distance)
    }
}

impl<'a> HitSearch<'a> {
    pub(in crate::battle) fn new(
        rules: &'a BattleRules,
        teams: &'a BTreeMap<usize, TeamState>,
        (units, projectiles, obstacles): (&'a [BattleUnit], &'a [Projectile], &'a [Obstacle]),
        decor: &'a [StandingDecor],
    ) -> Self {
        Self {
            rules,
            teams,
            units,
            projectiles,
            obstacles,
            decor,
            strikables: Vec::new(),
        }
    }

    /// Every hit of the tick, what guards something being struck before what it guards.
    pub(in crate::battle) fn find(mut self, threads: UnitThreads) -> Vec<FoundHit> {
        let mut attempts = self.attempts();
        if attempts.is_empty() {
            return Vec::new();
        }
        let units = self.units;
        let bodies = units
            .iter()
            .enumerate()
            .flat_map(|(index, unit)| Strikable::of_unit(UnitId(index), unit));
        let shells = self
            .projectiles
            .iter()
            .flat_map(|shot| Strikable::of_projectile(shot, &units[shot.owner.0]));
        let obstacles = self
            .obstacles
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_there())
            .map(|(index, o)| Strikable::of_obstacle(index, o));
        self.strikables.extend(bodies.chain(shells).chain(obstacles));
        if attempts.iter().any(Attempt::reaches_decor) {
            let decor = self.decor.iter().enumerate();
            let decor = decor.map(|(index, decor)| Strikable::of_decor(index, decor));
            self.strikables.extend(decor);
        }
        let mut found = Vec::new();
        if self.strikables.iter().any(|s| s.guards) {
            for attempt in &mut attempts {
                self.strike(attempt, true, &BTreeSet::new(), &mut found);
            }
        }
        let guarded = found.iter().map(|hit| hit.struck).collect();
        // Guards must be settled first. Independent shots can then search
        // the same immutable scene. Merge in attack order before applying
        // damage, so that priorities and the RNG are independent of timing.
        let search = |batch: &mut [Attempt<'a>], out: &mut Vec<FoundHit>| {
            for attempt in batch {
                self.strike(attempt, false, &guarded, out);
            }
        };
        if threads != UnitThreads::One && attempts.len() >= 12 {
            let middle = attempts.len() / 2;
            let (first, second) = attempts.split_at_mut(middle);
            let mut later = Vec::new();
            rayon::join(|| search(first, &mut found), || search(second, &mut later));
            found.append(&mut later);
        } else {
            search(&mut attempts, &mut found);
        }
        found
    }

    /// Everything that strikes in this tick, by unit, what has started last being first.
    ///
    /// The last hit a unit takes in a tick is the one that decides where it goes.
    fn attempts(&self) -> Vec<Attempt<'a>> {
        let units = self.units.iter().enumerate();
        let swings = units
            .filter(|(_, unit)| !unit.is_still)
            .flat_map(|(index, unit)| {
                let strikers = Striker::of_unit(UnitId(index), unit).enumerate();
                strikers.map(move |(layer, striker)| (StrikeSource::Swing { unit: index, layer }, striker))
            });
        let projectiles = self.projectiles.iter().enumerate();
        let projectiles = projectiles
            .filter(|(_, projectile)| projectile.can_strike() && !self.units[projectile.owner.0].is_still)
            .map(|(index, projectile)| {
                (
                    StrikeSource::Projectile(index),
                    Striker::of_projectile(projectile, &self.units[projectile.owner.0]),
                )
            });
        let mut attempts: Vec<_> = swings
            .chain(projectiles)
            .map(|(source, striker)| Attempt {
                source,
                hits: striker.hits(),
                striker,
                struck: BTreeSet::new(),
                stopped_at: None,
            })
            .filter(|attempt| !attempt.hits.is_empty())
            .collect();
        attempts.sort_by_key(|attempt| (attempt.striker.attacker, Reverse(attempt.striker.swing.rank())));
        attempts
    }

    /// Strikes either what guards something or the rest, except what `guarded` stops.
    fn strike(
        &self,
        attempt: &mut Attempt<'a>,
        guards: bool,
        guarded: &BTreeSet<Struck>,
        found: &mut Vec<FoundHit>,
    ) {
        for &(strike, ref volume) in &attempt.hits {
            if guards && volume.strikes_only_units {
                continue;
            }
            let mut touches: Vec<Touch> = self
                .strikables
                .iter()
                .filter(|strikable| strikable.guards == guards)
                .filter(|strikable| volume.strikes_only_units || !guarded.contains(&strikable.struck))
                .filter(|strikable| self.can_be_struck(attempt, strikable, (strike, volume)))
                .filter_map(|strikable| touch(&attempt.striker, volume, strikable))
                .collect();
            if let Some(start) = volume.nearest_to {
                touches.retain(|touch| attempt.stopped_at.is_none_or(|limit| touch.distance < limit));
                touches.sort_by(|first, second| first.nearer(second, start));
                touches.truncate(1);
                attempt.stopped_at = touches.first().map(|touch| touch.distance).or(attempt.stopped_at);
            }
            for touch in touches {
                let strikable = touch.strikable;
                if !attempt.struck.insert(strikable.struck) {
                    continue;
                }
                let covered = strikable.owner.filter(|_| strikable.covers_owner);
                attempt.struck.extend(covered.map(Struck::Unit));
                found.push(FoundHit {
                    source: attempt.source,
                    struck: strikable.struck,
                    spot: touch.part.spot.clone(),
                    impact: self.impact(attempt.source, &touch),
                    size: strikable.scale,
                    alters: strikable.alters.clone(),
                    is_unmarked: strikable.is_unmarked,
                    covered,
                    recoil: match volume.nearest_to {
                        Some(_) => touch.contact - volume.centre,
                        None => Vec3::ZERO,
                    },
                    report: self.report(attempt, strike, volume, &touch),
                });
            }
        }
    }

    // A ray through a shield can put the overlap midpoint thousands of
    // units behind the shield. Place the flash and sound at the entry
    // surface. Keep the original contact for hit ordering and scripts.
    fn impact(&self, source: StrikeSource, touch: &Touch) -> Vec3 {
        let (true, StrikeSource::Projectile(index)) = (touch.strikable.is_shield, source) else {
            return touch.contact;
        };
        let shot = &self.projectiles[index];
        let Some(tip) = shot.ray_tip() else {
            return touch.contact;
        };
        let shield = &touch.part.volume;
        if let Some(place) = shield.entry(shot.position, tip) {
            return place;
        }
        // A wide beam can graze the rim without crossing it centrally.
        let (low, high) = shield.bounds();
        if touch.contact.cmpge(low).all() && touch.contact.cmple(high).all() {
            touch.contact
        } else {
            touch.centre
        }
    }

    fn can_be_struck(
        &self,
        attempt: &Attempt,
        strikable: &Strikable,
        (strike, volume): (&StrikeDefinition, &StrikerVolume),
    ) -> bool {
        let striker = &attempt.striker;
        let can_hit = |struck| !attempt.struck.contains(&struck) && striker.swing.can_hit(struck);
        let is_itself = match (attempt.source, strikable.struck) {
            (StrikeSource::Swing { unit, .. }, Struck::Unit(struck)) => unit == struck.0,
            (StrikeSource::Projectile(index), Struck::Thing(number)) => {
                self.projectiles[index].number == number
            }
            _ => false,
        };
        let meets_owner = strike.reaches_owner && !striker.spares_owner || strikable.meets_owner;
        let is_shot = matches!(attempt.source, StrikeSource::Projectile(_));
        let is_own = strikable.owner == Some(striker.attacker);
        let resists = strike.spares_allies || strikable.resists_allies && !strike.reaches_bursting_allies;
        let is_reached = if volume.strikes_only_units {
            matches!(strikable.struck, Struck::Unit(_))
        } else {
            !strikable.is_safe && (strike.reaches_decor || !matches!(strikable.struck, Struck::Decor(_)))
        };
        !is_itself
            && is_reached
            && (is_shot || strikable.alters.is_empty())
            && (!is_own || meets_owner && !strikable.avoids_owner)
            && !(resists && strikable.team == Some(striker.team))
            && !strikable
                .owner
                .is_some_and(|owner| self.spares(striker.attacker, owner))
            && can_hit(strikable.struck)
            && (!strikable.guards || strikable.owner.is_none_or(|owner| can_hit(Struck::Unit(owner))))
    }

    /// Whether two units spare each other because one of them carries the other, which is its ally.
    fn spares(&self, first: UnitId, second: UnitId) -> bool {
        let [first_unit, second_unit] = [first, second].map(|id| &self.units[id.0]);
        let is_carried = |passenger: &BattleUnit, (id, carrier): (UnitId, &BattleUnit)| {
            let ride = passenger.state().ride;
            ride.is_some_and(|ride| ride.carrier == CarrierId::Unit(id))
                && !carrier.profile().borg.strikes_passengers
        };
        first_unit.state().team == second_unit.state().team
            && (is_carried(first_unit, (second, second_unit)) || is_carried(second_unit, (first, first_unit)))
    }

    /// What is known about a hit.
    fn report(
        &self,
        attempt: &Attempt,
        strike: &StrikeDefinition,
        volume: &StrikerVolume,
        touch: &Touch,
    ) -> HitReport {
        let striker = &attempt.striker;
        let owner = touch.strikable.owner;
        let place = match touch.strikable.struck {
            Struck::Unit(unit) => self.units[unit.0].state().position,
            Struck::Thing(_) | Struck::Obstacle(_) | Struck::Decor(_) => touch.centre,
        };
        let (heading, rise) = striker.push(strike, volume, (place, touch.centre));
        let mut report = HitReport {
            attacker: striker.attacker,
            victim: owner,
            strike: strike.clone(),
            contact: touch.contact,
            heading,
            rise,
            side: Heading::default(),
            across: 0.0,
            dealt: 0.0,
            is_shot: matches!(attempt.source, StrikeSource::Projectile(_)),
            is_low: false,
            is_ally: touch.strikable.team == Some(striker.team),
            is_guarded: touch.strikable.guards,
            is_shielded: touch.strikable.is_shield,
            is_withstood: false,
            is_harmless: false,
            affinity: NEUTRAL,
            scale: striker.strength,
            giver: self.side(striker.attacker.0),
            taker: self.taker(touch.strikable.struck, owner),
        };
        if let Struck::Unit(unit) = touch.strikable.struck {
            let victim = &self.units[unit.0];
            let state = victim.state();
            let body = victim.body();
            let middle = body
                .middle_joint
                .and_then(|joint| victim.pose().pose.in_slot(joint));
            let middle = middle.map_or(state.position.y + body.centre_height, |joint| joint.translation.y);
            let is_low = strike.reaction.is_low || touch.contact.y < middle;
            report.side = Heading::from_degrees(state.facing.turn_to(heading.turned(HALF_TURN)));
            let trunk = victim.pose().joint(victim.profile().borg.aim.joint);
            report.across = trunk.inverse().transform_point3(touch.contact).x;
            report.is_low = is_low && !strike.reaction.is_high;
            report.is_harmless = victim.is_harmless_on(touch.part.spot.joint());
            report.affinity = self.affinity(striker, victim);
        }
        report
    }

    /// What counts in a hit about what receives it, `owner` being the unit it is or belongs to.
    fn taker(&self, struck: Struck, owner: Option<UnitId>) -> HitSide {
        let obstacle = match struck {
            Struck::Obstacle(index) => self.obstacles.get(index),
            Struck::Unit(_) | Struck::Thing(_) | Struck::Decor(_) => None,
        };
        let of_obstacle = |obstacle: &Obstacle| HitSide {
            health: obstacle.health(),
            maximum_health: obstacle.definition().health,
            scale: NEUTRAL_SCALE,
            ..HitSide::default()
        };
        obstacle
            .map(of_obstacle)
            .or_else(|| owner.map(|owner| self.side(owner.0)))
            .unwrap_or_default()
    }

    /// What counts in a hit about a unit.
    fn side(&self, unit: usize) -> HitSide {
        let unit = &self.units[unit];
        let state = unit.state();
        let team = self.teams.get(&state.team).copied();
        let team = team.unwrap_or_else(|| TeamState::with_energy(0.0));
        // The energy of a team that cannot lose by it is not counted, except the one of the players.
        let is_counted = team.has_energy || team.only_players_cost;
        let is_machine = unit.spawn().mind.is_some();
        HitSide {
            is_machine,
            is_halved: is_machine && team.halves_machine,
            is_bursting: state.is_bursting,
            has_partner: state.partner.is_some(),
            handicap: team.handicap,
            growth: self.rules.further_levels.strikes(unit.spawn()),
            health: state.health,
            maximum_health: state.maximum_health,
            energy: if is_counted { team.energy } else { 0.0 },
            full_energy: if is_counted { team.full_energy } else { 0.0 },
            scale: state.size,
            position: state.position,
            feet_lift: state.feet_lift,
            leads_to: state.leads_to,
            form: state.form.clone(),
            colour: unit.spawn().colour.as_str().into(),
            withstands: unit
                .profile()
                .borg
                .resilience
                .withstands
                .iter()
                .map(Into::into)
                .collect(),
        }
    }

    fn affinity(&self, striker: &Striker, victim: &BattleUnit) -> f32 {
        let affinity = self.rules.affinities.get(&victim.profile().borg.affinity);
        affinity.map_or(NEUTRAL, |affinity| {
            affinity.multiplier(&striker.profile.borg.affinity)
        })
    }
}

/// Where a hit touches something, if it does.
fn touch<'a>(striker: &Striker, volume: &StrikerVolume, strikable: &'a Strikable) -> Option<Touch<'a>> {
    // The last parts are the first ones a hit looks for.
    let mut touches = strikable.parts.iter().rev().filter_map(|part| {
        let sides = part.side.as_ref().zip(volume.approach);
        if sides.is_some_and(|(side, approach)| !side.stops(approach)) {
            return None;
        }
        let contact = volume.volume.contact(&part.volume)?;
        Some(Touch {
            strikable,
            part,
            contact,
            centre: part.volume.centre(),
            distance: striker.distance(contact),
        })
    });
    match volume.nearest_to {
        Some(start) => touches.min_by(|first, second| first.nearer(second, start)),
        None => touches.next(),
    }
}
