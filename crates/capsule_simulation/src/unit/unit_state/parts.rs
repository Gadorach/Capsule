use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::part::DrawnPart;
use glam::Vec3;

use super::UnitState;
use crate::unit::{PartState, PartUse};

impl UnitState {
    /// Makes what it has lost come back.
    pub(crate) fn recover_parts(&mut self, borg: &BorgDefinition) {
        self.change_parts(borg, PartState::come_back);
    }

    /// Makes the weapon it uses appear and the other ones go away.
    pub(crate) fn grow_parts(&mut self, borg: &BorgDefinition) {
        self.change_parts(borg, PartState::grow);
    }

    fn change_parts(&mut self, borg: &BorgDefinition, change: fn(&mut PartState, &DrawnPart, PartUse)) {
        let weapon = self.upper.as_ref().unwrap_or(&self.body).sequence.weapon;
        let use_of_parts = PartUse {
            weapon,
            ammunition: &self.ammunition,
        };
        for (name, state) in &mut self.parts {
            if let Some(drawn) = borg.parts.get(name).and_then(|part| part.drawn.as_ref()) {
                change(state, drawn, use_of_parts);
            }
        }
    }

    /// Takes a part of its body away.
    pub(crate) fn lose_part(&mut self, name: String) {
        self.parts.entry(name).or_insert(PartState::WHOLE).lose();
    }

    /// Gives a part of its body back.
    pub(crate) fn regain_part(&mut self, name: &str) {
        if let Some(part) = self.parts.get_mut(name) {
            part.regain();
        }
    }

    /// Names of the parts of its body it has lost.
    pub(crate) fn missing_parts(&self) -> impl Iterator<Item = &str> {
        let missing = self.parts.iter().filter(|(_, part)| part.is_missing());
        missing.map(|(name, _)| name.as_str())
    }

    /// Names of the parts that nothing can leave from: the ones it has lost, and the ones that have no size.
    pub(crate) fn absent_parts(&self) -> impl Iterator<Item = &str> {
        let changes = self.part_changes.iter();
        let hidden = changes.filter(|(_, change)| change.size == Some(Vec3::ZERO));
        self.missing_parts().chain(hidden.map(|(name, _)| name.as_str()))
    }

    /// Size of a part of its body, 0 when it is not there.
    pub(crate) fn part_size(&self, name: &str) -> f32 {
        self.parts.get(name).unwrap_or(&PartState::WHOLE).shown_size()
    }
}
