use std::collections::BTreeSet;

use capsule_content::definition::borg::combat::ProjectileDefinition;
use rhai::ImmutableString;

use super::BattleUnit;
use crate::arena::Arena;
use crate::battle::BattleRules;
use crate::unit::ShotOrder;

/// What a unit shoots, and what it has left to shoot.
impl BattleUnit {
    /// Reloads for one tick.
    pub(super) fn reload(&mut self) {
        let state = self.scope.unit_mut();
        let ticks = state.tempo * state.reload_tempo;
        let layers = std::iter::once(&state.body).chain(&state.upper);
        let halted: BTreeSet<_> = layers.flat_map(|layer| layer.halted.clone()).collect();
        let coming_back = state.ammunition.iter_mut();
        for (_, ammunition) in coming_back.filter(|(name, _)| !halted.contains(name.as_str())) {
            ammunition.advance(ticks);
        }
    }

    /// The projectiles that leave for the ones asked for, except the ones without ammunition left.
    ///
    /// What is still away, or needs the floor when the unit is not on it, cannot leave and takes no ammunition.
    pub(super) fn take_shots(&mut self) -> Vec<ShotOrder> {
        let projectiles = &self.spawn.profile.borg.projectiles;
        let level = self.spawn.level;
        let state = self.scope.unit_mut();
        let is_on_floor = state.grounded && !state.stands_on_carrier();
        let is_mirrored = state.acting_layer().animation.is_mirrored;
        let mut leaving = Vec::new();
        for order in std::mem::take(&mut state.shots) {
            let mirrored = projectiles
                .get(order.name.as_str())
                .and_then(|shot| shot.mirrored.as_ref())
                .filter(|_| is_mirrored);
            let name = &mirrored.map_or_else(|| order.name.clone(), |other| other.as_str().into());
            let asked = projectiles.get(name.as_str());
            let is_ready = |shot: &&ProjectileDefinition| {
                let is_on_its_side = |side| side == state.fights_mirrored;
                shot.from_level.is_none_or(|lowest| lowest <= level)
                    && shot.fights_mirrored.is_none_or(is_on_its_side)
            };
            let Some(asked) = asked.filter(is_ready) else {
                continue;
            };
            let missing: BTreeSet<_> = state.absent_parts().map(str::to_owned).collect();
            let has_double = state.double.is_some();
            let has_target = state.target.is_some();
            let is_whole = |shot: &&str| {
                let shot = projectiles.get(*shot);
                shot.is_some_and(|shot| {
                    (is_on_floor || !shot.leaves_floor)
                        && (has_double || !shot.leaves_double)
                        && (has_target || !shot.needs_target)
                        && shot.needed_parts().all(|part| !missing.contains(part))
                })
            };
            let leaders = || std::iter::once(name.as_str()).chain(asked.in_turn.iter().map(String::as_str));
            let turn = state.turns.get(name).copied().unwrap_or_default();
            let leader = if asked.first_there {
                leaders().find(is_whole)
            } else if asked.is_counted {
                let ammunition = asked.ammunition.as_ref();
                let left = ammunition.and_then(|name| state.ammunition.get(name.as_str()));
                let left = left.map_or(0, |ammunition| ammunition.count.saturating_sub(1));
                leaders().nth(left as usize % (asked.in_turn.len() + 1))
            } else {
                leaders().nth(turn)
            };
            let leader = leader.and_then(|leader| Some((leader, projectiles.get(leader)?)));
            let Some((leader, shot)) = leader else {
                continue;
            };
            let volley = std::iter::once(leader).chain(shot.with.iter().map(String::as_str));
            let volley: Vec<_> = volley.filter(is_whole).collect();
            if volley.is_empty() {
                continue;
            }
            if let Some(ammunition) = &asked.ammunition
                && !state.spend(ammunition)
            {
                if asked.tells_lack {
                    state.missed_ammunition.insert(ammunition.into());
                }
                continue;
            }
            state
                .turns
                .insert(name.clone(), (turn + 1) % (asked.in_turn.len() + 1));
            let taken = volley.iter().filter_map(|shot| projectiles.get(*shot));
            for part in taken.flat_map(|shot| &shot.takes) {
                state.lose_part(part.clone());
            }
            let volley = volley.into_iter().map(ImmutableString::from);
            leaving.extend(volley.map(|name| ShotOrder {
                name,
                ..order.clone()
            }));
        }
        leaving
    }

    /// Learns what it has shot that is still there.
    pub(in crate::battle) fn list_launched(&mut self, shots: Vec<ImmutableString>) {
        self.scope.unit_mut().launched = shots;
    }

    /// Gives it back what something it has shot took: the parts of its body that do not come back by themselves, and the
    /// ammunition once all those that left with them are there.
    pub(in crate::battle) fn take_back(
        &mut self,
        shot: &ProjectileDefinition,
        rules: &BattleRules,
        arena: &Arena,
    ) {
        let borg = &self.spawn.profile.borg;
        let state = self.scope.unit_mut();
        for name in &shot.takes {
            let drawn = borg.parts.get(name).and_then(|part| part.drawn.as_ref());
            // What gives its ammunition back is whole again, even if it would grow with the next one.
            if shot.gives_back.is_some() || drawn.is_none_or(|drawn| drawn.returns.is_none()) {
                state.regain_part(name);
            }
        }
        // What is back is shown as soon as what it was is gone.
        if !shot.takes.is_empty() {
            self.take_pose(rules, arena, true);
        }
        let Some(name) = &shot.gives_back else {
            return;
        };
        let borg = &self.spawn.profile.borg;
        let state = self.scope.unit_mut();
        let others = borg.projectiles.values();
        let others = others.filter(|other| other.gives_back.as_ref() == Some(name));
        let is_whole = others
            .flat_map(|other| &other.takes)
            .all(|part| state.missing_parts().all(|missing| missing != part));
        if is_whole && let Some(ammunition) = state.ammunition.get_mut(name) {
            ammunition.give_back();
        }
    }
}
