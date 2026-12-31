use std::sync::Arc;

use super::fusion::{Fusion, FusionMember};
use super::{BattleEvent, UnitSpawn};
use crate::battle::{Battle, BattleError, BattleUnit, NewBody};
use crate::unit::{PartnerState, UnitId};

/// Share of the way between two units that is halfway.
const HALF: f32 = 0.5;
/// Hit points a unit has at least when it parts from another one.
const LEAST_HEALTH: f32 = 1.0;

impl Battle {
    /// Makes two of the units that call for the burst of their team go and become one, and tells whether two of them can.
    pub(in crate::battle) fn bring_together(&mut self, callers: &[usize]) -> bool {
        let pair = callers.iter().enumerate().find_map(|(place, &first)| {
            let fusion = self.units[first].profile().borg.fusion.as_ref()?;
            callers[place + 1..].iter().find_map(|&second| {
                let result = fusion.with.get(&self.units[second].profile().id)?.clone();
                let pair = if fusion.leads {
                    [first, second]
                } else {
                    [second, first]
                };
                Some((pair, result))
            })
        });
        let Some((pair, result)) = pair else {
            return false;
        };
        for unit in pair {
            self.units[unit].interrupt(&self.rules.definition.fusion.meeting);
        }
        let members = pair.map(|unit| {
            let spawn = self.units[unit].spawn();
            FusionMember {
                unit,
                profile: Arc::clone(&spawn.profile),
                colour: spawn.colour.clone(),
                level: spawn.level,
            }
        });
        self.fusions.push(Fusion {
            members,
            result,
            driver: None,
        });
        self.show_fusion(pair);
        true
    }

    /// Whether two units of a team are on their way to become one.
    pub(in crate::battle) fn has_meeting(&self, team: usize) -> bool {
        let mut meetings = self.fusions.iter().filter(|fusion| fusion.driver.is_none());
        meetings.any(|fusion| self.team_of(fusion) == team)
    }

    /// Tells the units that become one, or are one, about each other.
    pub(in crate::battle) fn introduce_partners(&mut self) {
        for fusion in &self.fusions {
            let [first, second] = fusion.members.each_ref().map(|member| member.unit);
            let partners = [(first, second), (second, first)]
                .map(|(unit, other)| (unit, self.partner_state([first, second], other)));
            for (unit, partner) in partners {
                self.units[unit].meet(partner);
            }
        }
    }

    /// Makes the units that have met one, moves those that are part of another one, and parts those whose burst is over.
    pub(in crate::battle) fn follow_fusions(&mut self) -> Result<(), BattleError> {
        let mut kept = Vec::with_capacity(self.fusions.len());
        for mut fusion in std::mem::take(&mut self.fusions) {
            let has_met = |member: &FusionMember| self.units[member.unit].state().fuses;
            if fusion.driver.is_none() && fusion.members.iter().all(has_met) {
                fusion.driver = Some(self.unite(&fusion)?);
            }
            fusion.seat_rider(&mut self.units);
            if self.goes_on(&fusion) {
                kept.push(fusion);
            } else {
                self.part(&fusion)?;
            }
        }
        self.fusions = kept;
        Ok(())
    }

    /// Puts the units that are part of one where it is.
    pub(in crate::battle) fn seat_riders(&mut self) {
        for fusion in &self.fusions {
            fusion.seat_rider(&mut self.units);
        }
    }

    /// Defeats the units that are part of one whose hit points are gone, along with it.
    pub(in crate::battle) fn defeat_riders(&mut self) {
        for fusion in &self.fusions {
            let Some(place) = fusion.driver else {
                continue;
            };
            let crew = [place, 1 - place].map(|place| fusion.members[place].unit);
            if let Ok([driver, rider]) = self.units.get_disjoint_mut(crew) {
                rider.fall_with(driver);
            }
        }
    }

    fn team_of(&self, fusion: &Fusion) -> usize {
        self.units[fusion.members[0].unit].state().team
    }

    /// What the partner of one of two units is, the first of the two being the one that leads.
    fn partner_state(&self, members: [usize; 2], partner: usize) -> PartnerState {
        let [first, second] = members.map(|unit| self.units[unit].state());
        let unit = &self.units[partner];
        let state = unit.state();
        let body = &unit.profile().borg.body;
        let halfway = first.position.lerp(second.position, HALF);
        let floor = self.arena.floor_at(halfway.x, halfway.z, halfway.y + body.height);
        PartnerState {
            leads: members[0] == partner,
            position: state.position,
            facing: state.facing,
            height: body.height,
            size: state.size,
            stance: state.body.stance.clone(),
            role: state.body.role.clone(),
            is_played: unit.spawn().mind.is_none(),
            is_ready: state.is_ready,
            fusion_step: state.fusion_step,
            middle: halfway.with_y(floor.height),
            aim: first.target.map(|target| target.point),
        }
    }

    /// Turns two units that have met into one borg, and gives the place of the one that moves it.
    fn unite(&mut self, fusion: &Fusion) -> Result<usize, BattleError> {
        let rules = &self.rules.definition.fusion;
        let profile = |id| {
            let profile = self.profiles.get(id).cloned();
            profile.ok_or_else(|| BattleError::UnloadedBorg { borg: id.clone() })
        };
        let body = profile(&fusion.result.into)?;
        let rider = profile(&fusion.result.rider)?;
        let units = fusion.members.each_ref().map(|member| &self.units[member.unit]);
        let [first_is_played, second_is_played] = units.map(|unit| unit.spawn().mind.is_none());
        let driver = usize::from(second_is_played && !first_is_played);
        let sum = |part: fn(&BattleUnit) -> f32| units.iter().map(|unit| part(unit)).sum::<f32>();
        let health = sum(|unit| unit.state().health);
        let maximum_health = sum(|unit| unit.state().maximum_health);
        let levels = fusion.members.each_ref().map(|member| member.level);
        let level = levels.iter().sum::<i32>() / levels.len() as i32;
        let ticks = rules.ticks;
        for (place, member) in fusion.members.iter().enumerate() {
            let profile = if place == driver { &body } else { &rider };
            self.units[member.unit].become_borg(
                &self.rules,
                NewBody {
                    profile: Arc::clone(profile),
                    colour: fusion.members[0].colour.clone(),
                    level,
                    health,
                    maximum_health,
                    first: rules.showing.clone(),
                },
            )?;
        }
        self.events.push(BattleEvent::Fused {
            unit: UnitId(fusion.members[driver].unit),
        });
        let team = self.team_of(fusion);
        if let Some(team) = self.teams.get_mut(&team) {
            team.burst.start(ticks);
        }
        Ok(driver)
    }

    /// Whether two units still meet, or are still one.
    fn goes_on(&self, fusion: &Fusion) -> bool {
        let rules = &self.rules.definition.fusion;
        let units = fusion.members.each_ref().map(|member| &self.units[member.unit]);
        if units.iter().any(|unit| unit.state().is_gone) {
            return false;
        }
        let Some(driver) = fusion.driver else {
            return units.iter().all(|unit| unit.state().is_doing(&rules.meeting));
        };
        let driver = units[driver];
        let team = self.teams.get(&self.team_of(fusion));
        let stance = driver.state().body.stance.as_str();
        !driver.is_fighting()
            || team.is_some_and(|team| team.burst.is_active())
            || rules.holding_stances.iter().any(|holding| holding == stance)
    }

    /// Lets two units go their own ways, each of them being its own borg again.
    fn part(&mut self, fusion: &Fusion) -> Result<(), BattleError> {
        for member in &fusion.members {
            let unit = &mut self.units[member.unit];
            // Another borg may already have come in the place of one that has left.
            if unit.state().partner.is_none() {
                continue;
            }
            unit.leave_partner();
            if fusion.driver.is_none() || unit.state().is_gone {
                continue;
            }
            let state = unit.state();
            let share = state.health / state.maximum_health;
            let own = UnitSpawn {
                profile: Arc::clone(&member.profile),
                colour: member.colour.clone(),
                level: member.level,
                ..unit.spawn().clone()
            };
            let maximum_health = own.health(&self.rules.further_levels)?;
            let body = NewBody {
                profile: own.profile,
                colour: own.colour,
                level: own.level,
                health: (maximum_health * share).floor().max(LEAST_HEALTH),
                maximum_health,
                first: self.rules.definition.first_action.clone(),
            };
            unit.become_borg(&self.rules, body)?;
        }
        if fusion.driver.is_some() {
            let [_, follower] = &fusion.members;
            self.units[follower.unit].show_parting(&self.rules.definition.fusion);
        }
        Ok(())
    }
}
