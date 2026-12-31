use super::target_choice::TargetChoice;
use crate::input::TargetAsk;
use crate::unit::{Struck, Target, UnitId};

/// What a unit aims at, which it keeps until that leaves or until the player asks for something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct TargetLock {
    /// What it aims at.
    aimed: Option<Struck>,
    /// The enemy it goes back to after an ally.
    enemy: Option<Struck>,
    /// Place of the last enemy it has chosen, among those it could choose.
    enemy_place: usize,
    /// Place of the last ally it has chosen, among those it could choose.
    ally_place: usize,
}

impl TargetLock {
    /// What a unit aims at now, `carrier` giving the unit another one has become a part of.
    pub(super) fn follow(
        mut self,
        choice: &TargetChoice,
        carrier: impl Fn(UnitId) -> Option<UnitId>,
    ) -> Self {
        let before = self.aimed;
        if !choice.unit.input().keeps_target {
            self.answer(choice);
        }
        if self.aimed == before {
            self.aimed = match before {
                None => choice.nearest(false),
                Some(aimed) => {
                    let carrier = aimed.as_unit().and_then(carrier).map(Struck::Unit);
                    carrier.or_else(|| choice.is_there(aimed).then_some(aimed))
                }
            };
        }
        self
    }

    /// What a unit aims at now as long as something keeps its aim on a unit, or where it was.
    pub(super) fn held(self, held: Option<Struck>) -> Self {
        Self {
            aimed: held.or(self.aimed),
            ..self
        }
    }

    /// The target as the unit sees it.
    pub(super) fn target(&self, choice: &TargetChoice) -> Option<Target> {
        choice.target(self.aimed?)
    }

    /// Changes the target when the unit asks for it.
    fn answer(&mut self, choice: &TargetChoice) {
        let input = choice.unit.input();
        if self.aimed.is_some_and(|aimed| choice.is_ally(aimed)) {
            if !input.ally_target {
                self.go_back(choice);
            }
            return;
        }
        match input.target_ask {
            Some(TargetAsk::Next) => self.go_to_enemy(choice, |place, _| place + 1),
            Some(TargetAsk::Previous) => {
                self.go_to_enemy(choice, |place, count| place.checked_sub(1).unwrap_or(count - 1));
            }
            Some(TargetAsk::Ally) => {
                self.enemy = self.aimed;
                self.go_to_ally(choice);
            }
            None => {}
        }
    }

    /// Aims at the enemy it had before the ally, or at the next one when it has left.
    fn go_back(&mut self, choice: &TargetChoice) {
        if self.enemy.is_some_and(|enemy| choice.can_be_chosen(enemy)) {
            self.aimed = self.enemy;
        } else {
            self.go_to_enemy(choice, |place, _| place + 1);
        }
    }

    /// Aims at another enemy, `step` giving its place from the one of the last enemy and from how many there are.
    fn go_to_enemy(&mut self, choice: &TargetChoice, step: impl Fn(usize, usize) -> usize) {
        if self.aimed.is_none() {
            self.aimed = choice.nearest(false);
            return;
        }
        let enemies = choice.enemies();
        if enemies.is_empty() {
            return;
        }
        let place = enemies.iter().position(|enemy| Some(*enemy) == self.aimed);
        let place = step(place.unwrap_or(self.enemy_place), enemies.len());
        self.enemy_place = place_in(place, enemies.len());
        self.aimed = Some(enemies[self.enemy_place]);
    }

    /// Aims at the ally after the last one.
    fn go_to_ally(&mut self, choice: &TargetChoice) {
        if self.aimed.is_none() {
            self.aimed = choice.nearest(true);
            return;
        }
        let allies = choice.others(true);
        let place = place_in(self.ally_place + 1, allies.len());
        if let Some(ally) = allies.get(place) {
            self.ally_place = place;
            self.aimed = Some(*ally);
        }
    }
}

/// A place among a number of units, after the last of which comes the first.
const fn place_in(place: usize, count: usize) -> usize {
    if place < count { place } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_aim_goes_to_what_is_held_and_stays_where_it_was_without_it() {
        let [enemy, held] = [1, 2].map(|unit| Some(Struck::Unit(UnitId(unit))));
        let lock = TargetLock {
            aimed: enemy,
            ..TargetLock::default()
        };
        assert_eq!(lock.held(held).aimed, held);
        assert_eq!(lock.held(None), lock);
    }
}
