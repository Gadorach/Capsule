use capsule_simulation::battle::{Battle, BattleOutcome, UnitTally};
use serde::Serialize;

use super::aimers::aimers;
use super::{
    BlowReport, EventReport, HitMark, ProjectileReport, SeatReport, SeenSeat, TeamReport, UnitReport,
};

/// A battle, as a screen over it knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BattleReport {
    /// Ticks left, when the battle has an end.
    pub ticks_left: Option<u32>,
    /// Whether a unit is still appearing.
    pub expects_units: bool,
    /// Whether nothing moves for now, except units that show what they do.
    pub stands_still: bool,
    /// The team whose units show it.
    pub shown_team: Option<usize>,
    /// Whether the battle has ended.
    pub is_over: bool,
    /// The team that has won, if there is one.
    pub winner: Option<usize>,
    /// What has beaten the first team that lost, unless the time was over.
    pub last_blow: Option<BlowReport>,
    /// How many views share the screen of this computer.
    pub views: usize,
    /// The views, the first one being the one of the first player, whatever computer shows them.
    pub seats: Vec<SeatReport>,
    /// The units.
    pub units: Vec<UnitReport>,
    /// The teams.
    pub teams: Vec<TeamReport>,
    /// What flies.
    pub projectiles: Vec<ProjectileReport>,
    /// The hits of the last tick.
    pub hits: Vec<HitMark>,
    /// What has happened in the last tick.
    pub events: Vec<EventReport>,
    /// What each unit of the list has done, once the battle has ended.
    pub tallies: Vec<UnitTally>,
}

/// What a report is made from.
#[derive(Debug, Clone)]
pub struct ReportRequest<'a> {
    /// The battle.
    pub battle: &'a Battle,
    /// The views.
    pub seats: Vec<SeenSeat>,
    /// Whether the battle has gone on in the last tick.
    pub has_run: bool,
}

impl BattleReport {
    /// Reads a battle.
    #[must_use]
    pub fn new(request: &ReportRequest) -> Self {
        let battle = request.battle;
        let events = if request.has_run { battle.events() } else { &[] };
        let hits = if request.has_run { battle.hits() } else { &[] };
        let outcome = battle.outcome();
        let units = battle.units();
        let mut units: Vec<_> = units
            .map(|(id, unit)| UnitReport::new(battle, id, unit))
            .collect();
        let projectiles: Vec<_> = battle.projectiles().iter().map(ProjectileReport::from).collect();
        let fighters = units.iter();
        let fighters = fighters.map(|unit| unit.target.filter(|_| unit.is_there && !unit.is_defeated));
        let aimed_by = aimers(units.len(), fighters);
        let shot_by = aimers(
            units.len(),
            projectiles.iter().map(|projectile| projectile.target),
        );
        for ((unit, aimed_by), shot_by) in units.iter_mut().zip(aimed_by).zip(shot_by) {
            (unit.aimed_by, unit.shot_by) = (aimed_by, shot_by);
        }
        let ended = battle.units().filter(|_| outcome.is_some());
        Self {
            ticks_left: battle.clock().map(|clock| clock.ticks),
            expects_units: battle.expects_units(),
            stands_still: battle.stands_still(),
            shown_team: battle.shown_team(),
            is_over: outcome.is_some(),
            winner: outcome.and_then(|outcome| match outcome {
                BattleOutcome::Won(team) => Some(team),
                BattleOutcome::Draw => None,
            }),
            last_blow: battle.last_blow().map(BlowReport::from),
            views: request.seats.iter().filter(|seat| seat.place.is_some()).count(),
            seats: request
                .seats
                .iter()
                .map(|seat| SeatReport::new(battle, seat))
                .collect(),
            units,
            teams: battle.teams().values().map(TeamReport::from).collect(),
            projectiles,
            hits: hits.iter().filter_map(HitMark::of).collect(),
            events: events.iter().map(EventReport::from).collect(),
            tallies: ended.filter_map(|(id, _)| battle.tally(id).copied()).collect(),
        }
    }
}
