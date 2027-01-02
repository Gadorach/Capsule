use std::collections::BTreeMap;

use capsule_content::definition::battle::{
    CommanderPlan, Engagement, SquadMember, TeamPlan, TimeOut, WaveAct, WaveSource, WaveUnit,
};
use capsule_content::definition::common::DefinitionId;
use fastrand::Rng;

use super::forces::BorgOrder;
use super::{
    Arrival, BurstState, Forces, SlotOwner, Squad, StartPlace, UnitSlot, WaveColour, WaveMoment, WaveTrack,
};
use crate::battle::{Battle, BattleClock, BattleError, BattleEvent, BattleUnit, TeamState, UnitSpawn};
use crate::luck::Draw;
use crate::unit::UnitId;

/// Team that wins or loses when the time is over.
const FIRST_TEAM: usize = 0;
const OTHER_TEAM: usize = 1;

impl Battle {
    /// Starts the plan of a battle: its commanders come at once, and the others during the battle.
    ///
    /// # Errors
    /// Fails when a borg cannot start or a script fails.
    pub fn deploy(&mut self, forces: Forces) -> Result<(), BattleError> {
        self.chance = Rng::with_seed(forces.seed);
        let ending = forces.plan.ending;
        self.clock = ending.time.map(|ticks| BattleClock {
            ticks,
            loser: match ending.time_out {
                Some(TimeOut::Win) => Some(OTHER_TEAM),
                Some(TimeOut::Lose) | None => Some(FIRST_TEAM),
                Some(TimeOut::Draw) => None,
            },
        });
        let mut tracks_by_rank = BTreeMap::new();
        for (team, plan) in forces.plan.teams.iter().enumerate() {
            let mut state = self.team_state(&forces, team, plan)?;
            let places = self.arena.returns().places.get(team).map_or(0, Vec::len);
            state.next_rank = self.chance.index(places.max(1));
            self.teams.insert(team, state);
            let first_units = plan
                .commanders
                .iter()
                .filter(|commander| !commander.squad.is_empty());
            let first_units = first_units.count() as u32;
            let tracks = plan.waves.iter().cloned().enumerate();
            tracks_by_rank.extend(tracks.map(|(rank, steps)| {
                let track = WaveTrack::new(team, first_units, steps);
                ((rank, team), track)
            }));
        }
        // The first list of each team goes before the second ones.
        self.tracks = tracks_by_rank.into_values().collect();
        for (team, plan) in forces.plan.teams.iter().enumerate() {
            for commander in &plan.commanders {
                let squad = self.squad(&forces, team, commander)?;
                let Some(first) = squad.first().cloned() else {
                    continue;
                };
                let last_resort = self.last_resort(&forces, team, commander)?;
                let rank = self.teams.get(&team).map_or(0, |team| team.next_rank);
                let place = self.arrival().first(&first, &commander.start, rank);
                let spawn = self.arriving(first, place, commander.start.arrival);
                let health: Vec<_> = commander.squad.iter().map(|member| member.health).collect();
                let own = health[0];
                let squad = Squad::new(squad, commander.repeats)
                    .with_health(&health)
                    .with_last_resort(last_resort);
                let id = self.add(spawn, UnitSlot::squad(squad))?;
                if let Some(health) = own {
                    self.units[id.0].start_with(health as f32);
                }
            }
        }
        self.forces = Some(forces);
        for index in 0..self.tracks.len() {
            self.follow_track(index, WaveColour::Usual)?;
        }
        Ok(())
    }

    /// Puts a unit in the first free slot.
    pub(in crate::battle) fn add(
        &mut self,
        spawn: UnitSpawn,
        mut slot: UnitSlot,
    ) -> Result<UnitId, BattleError> {
        let index = self.free_slot().unwrap_or(self.units.len());
        let id = UnitId(index);
        slot.is_silent = self.silences_everyone;
        if let Some(team) = self.teams.get_mut(&spawn.team) {
            slot.rank = team.next_rank;
            team.next_rank += 1;
        }
        let prepared = self.profiles.take_values(&spawn.profile, self.units.get(index));
        let mut unit = BattleUnit::new(&self.rules, spawn, self.chance.u64(..), prepared)?;
        // Build each slot's immutable tables before combat, including
        // reserves. No attack, partner choice or random draw is advanced.
        let forms = self.fighter_forms(unit.profile());
        unit.prepare_forms(&forms);
        if let Some(squad) = slot.squad_of() {
            for member in squad.waiting() {
                unit.prepare_forms(&self.fighter_forms(&member.profile));
            }
        }
        if index < self.units.len() {
            self.units[index] = unit;
            self.slots[index] = slot;
        } else {
            self.units.push(unit);
            self.slots.push(slot);
        }
        self.events.push(BattleEvent::Arrived { unit: id });
        Ok(id)
    }

    /// What finds the places of the units that come now.
    pub(in crate::battle) fn arrival(&mut self) -> Arrival<'_> {
        Arrival {
            arena: &self.arena,
            force: &self.rules.definition.force,
            units: &self.units,
            slots: &self.slots,
            chance: &mut self.chance,
        }
    }

    /// Gives a unit its place and the way it appears, by number.
    pub(in crate::battle) fn arriving(&self, spawn: UnitSpawn, place: StartPlace, arrival: u32) -> UnitSpawn {
        let arrivals = &self.rules.definition.force.arrivals;
        UnitSpawn {
            position: place.position,
            facing: place.facing,
            arrival: arrivals.get(arrival as usize).cloned(),
            ..spawn
        }
    }

    /// Does what the plan has for this moment.
    pub(in crate::battle) fn follow_plan(&mut self) -> Result<(), BattleError> {
        if self.outcome().is_some() {
            return Ok(());
        }
        for index in 0..self.tracks.len() {
            self.follow_track(index, WaveColour::Drawn)?;
            let moment = self.wave_moment(self.tracks[index].team);
            self.tracks[index].advance(moment);
        }
        Ok(())
    }

    /// Does the steps of a list that can happen now.
    fn follow_track(&mut self, index: usize, colour: WaveColour) -> Result<(), BattleError> {
        let team = self.tracks[index].team;
        // Each step can happen once in a tick.
        for _ in 0..self.tracks[index].length() {
            let moment = self.wave_moment(team);
            let Some(act) = self.tracks[index].ready(moment).cloned() else {
                break;
            };
            if matches!(act, WaveAct::Send(_)) && !self.has_free_slot() {
                break;
            }
            self.act(team, act, colour)?;
            self.tracks[index].follow();
        }
        Ok(())
    }

    fn act(&mut self, team: usize, act: WaveAct, colour: WaveColour) -> Result<(), BattleError> {
        match act {
            WaveAct::Send(unit) => self.send(team, &unit, colour)?,
            WaveAct::Silence { commander } => self.silence(commander.as_ref(), true),
            WaveAct::EndSilence { commander } => self.silence(commander.as_ref(), false),
            WaveAct::Speak {
                commander,
                text,
                shows_face,
                ..
            } => self.events.push(BattleEvent::Spoke {
                commander,
                text,
                shows_face,
            }),
            WaveAct::Watch {
                borg,
                joint,
                distance,
                ticks,
                stops,
            } => self.events.push(BattleEvent::Watched {
                borg,
                joint,
                distance,
                ticks,
                stops,
            }),
            WaveAct::Music { number } => self.events.push(BattleEvent::MusicChanged { number }),
            WaveAct::Repeat { .. } | WaveAct::Nothing => {}
        }
        Ok(())
    }

    /// Makes a unit of a wave come.
    fn send(&mut self, team: usize, unit: &WaveUnit, colour: WaveColour) -> Result<(), BattleError> {
        let (Some(forces), WaveSource::Borg(borg)) = (&self.forces, &unit.source) else {
            return Ok(());
        };
        let mut spawn = forces.spawn(&self.profiles, &wave_order(team, unit, borg))?;
        let draws = &forces.plan.wave_colours;
        if colour == WaveColour::Drawn
            && let Some(draw) = draws
                .iter()
                .find(|draw| self.chance.u32(0..draw.one_in.max(1)) == 0)
            && let Some(colour) = self.chance.pick(&draw.colours)
            && spawn.profile.borg.appearances.contains_key(colour)
        {
            spawn.colour.clone_from(colour);
        }
        let place = self.arrival().wave(&spawn, &unit.start);
        let spawn = self.arriving(spawn, place, unit.start.arrival);
        self.add(spawn, UnitSlot::wave(unit.is_special, unit.is_marked))?;
        Ok(())
    }

    /// Silences or lets speak the units of someone, or everyone.
    fn silence(&mut self, commander: Option<&DefinitionId>, is_silent: bool) {
        if commander.is_none() {
            self.silences_everyone = is_silent;
        }
        for (unit, slot) in self.units.iter().zip(&mut self.slots) {
            if commander.is_none() || unit.spawn().commander.as_ref() == commander {
                slot.is_silent = is_silent;
            }
        }
    }

    fn free_slot(&self) -> Option<usize> {
        let mut slots = self.units.iter().zip(&self.slots);
        slots.position(|(unit, slot)| unit.state().is_gone && slot.is_free())
    }

    fn has_free_slot(&self) -> bool {
        self.units.len() < self.rules.definition.force.most_units || self.free_slot().is_some()
    }

    /// What the lists of a team depend on now.
    fn wave_moment(&self, team: usize) -> WaveMoment {
        let mut count = WaveMoment {
            is_spoken: self.is_spoken,
            ..WaveMoment::default()
        };
        for (unit, slot) in self.units.iter().zip(&self.slots) {
            let is_there = !unit.state().is_gone || slot.is_taken();
            match slot.owner {
                SlotOwner::Wave { is_special } if is_there && unit.state().team == team => {
                    if is_special {
                        count.special += 1;
                    } else {
                        count.units += 1;
                    }
                }
                _ => {}
            }
        }
        count
    }

    fn team_state(&self, forces: &Forces, team: usize, plan: &TeamPlan) -> Result<TeamState, BattleError> {
        let force = &self.rules.definition.force;
        let mut counted = Vec::new();
        for commander in &plan.commanders {
            if commander.is_player || !plan.only_players_cost {
                counted.extend(self.squad(forces, team, commander)?);
            }
        }
        if !plan.only_players_cost {
            for step in plan.waves.iter().flatten() {
                if let WaveAct::Send(unit) = &step.act
                    && let WaveSource::Borg(borg) = &unit.source
                {
                    counted.push(forces.spawn(&self.profiles, &wave_order(team, unit, borg))?);
                }
            }
        }
        let cost: f32 = counted.iter().map(|spawn| spawn.cost(force)).sum();
        let energy = plan
            .energy
            .unwrap_or_else(|| (cost / force.energy_step).floor() * force.energy_step);
        Ok(TeamState {
            has_energy: plan.has_energy,
            only_players_cost: plan.only_players_cost,
            marked_left: plan.marked_to_lose,
            handicap: plan.handicap.unwrap_or(force.handicap),
            halves_machine: plan.halves_machine,
            burst: BurstState::new(&self.rules.definition.burst),
            gathers_by_commander: plan.gathers_by_commander,
            ..TeamState::with_energy(energy)
        })
    }

    /// What goes on in the place of a commander once the last borg is defeated.
    fn last_resort(
        &self,
        forces: &Forces,
        team: usize,
        commander: &CommanderPlan,
    ) -> Result<Option<UnitSpawn>, BattleError> {
        let outlives_squads = forces
            .plan
            .teams
            .get(team)
            .is_some_and(|team| team.outlives_squads);
        let borg = self.rules.definition.force.last_resort.as_ref();
        let Some(borg) = borg.filter(|_| outlives_squads) else {
            return Ok(None);
        };
        let member = SquadMember {
            borg: borg.clone(),
            colour: None,
            level: None,
            health: None,
        };
        let spawn = self.member(forces, team, commander, &member)?;
        Ok(Some(UnitSpawn {
            is_free: true,
            ..spawn
        }))
    }

    /// The borgs of a commander, in order.
    fn squad(
        &self,
        forces: &Forces,
        team: usize,
        commander: &CommanderPlan,
    ) -> Result<Vec<UnitSpawn>, BattleError> {
        let members = commander.squad.iter();
        members
            .map(|member| self.member(forces, team, commander, member))
            .collect()
    }

    /// A borg that someone leads.
    fn member(
        &self,
        forces: &Forces,
        team: usize,
        commander: &CommanderPlan,
        member: &SquadMember,
    ) -> Result<UnitSpawn, BattleError> {
        forces.spawn(
            &self.profiles,
            &BorgOrder {
                borg: &member.borg,
                colour: member.colour.as_ref(),
                level: member.level.unwrap_or(commander.level),
                team,
                is_player: commander.is_player,
                has_stand_in: commander.has_stand_in,
                skill: commander.skill,
                engagement: Engagement::default(),
                refusals: &[],
                commander: commander.commander.as_ref(),
                manner: commander.manner,
            },
        )
    }
}

const fn wave_order<'a>(team: usize, unit: &'a WaveUnit, borg: &'a DefinitionId) -> BorgOrder<'a> {
    BorgOrder {
        borg,
        colour: None,
        level: unit.level,
        team,
        is_player: false,
        has_stand_in: false,
        skill: unit.skill,
        engagement: unit.engagement,
        refusals: unit.refusals.as_slice(),
        commander: unit.commander.as_ref(),
        manner: unit.manner,
    }
}
