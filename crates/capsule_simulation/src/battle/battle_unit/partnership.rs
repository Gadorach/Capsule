use capsule_content::definition::FusionRules;

use super::BattleUnit;
use crate::unit::{PartnerState, UnitSound};

impl BattleUnit {
    /// Makes the unit start the action of a role at the next tick.
    pub(in crate::battle) fn interrupt(&mut self, role: &str) {
        self.scope.unit_mut().interruption = Some(role.into());
    }

    /// Tells the unit about the one it becomes one with.
    pub(in crate::battle) fn meet(&mut self, partner: PartnerState) {
        self.scope.unit_mut().partner = Some(partner);
    }

    /// Makes the unit follow the one it is part of.
    pub(in crate::battle) fn ride(&mut self, driver: &Self) {
        self.pose.clone_from(&driver.pose);
        self.scope.unit_mut().follow(driver.state());
    }

    /// Loses the hit points of the one it is part of once none of them is left, to the same unit.
    pub(in crate::battle) fn fall_with(&mut self, driver: &Self) {
        let driver = driver.state();
        if driver.health > 0.0 {
            return;
        }
        let state = self.scope.unit_mut();
        state.health = driver.health;
        state.hit.clone_from(&driver.hit);
    }

    /// Makes the unit one of its own again.
    pub(in crate::battle) fn leave_partner(&mut self) {
        let state = self.scope.unit_mut();
        state.partner = None;
        state.fusion_step = 0;
        state.fuses = false;
        state.is_carried = false;
        state.is_ready = false;
    }

    /// Shows and makes heard that the unit has just left the one it was part of.
    pub(in crate::battle) fn show_parting(&mut self, rules: &FusionRules) {
        let state = self.scope.unit_mut();
        let effect = rules.parting_effect.iter();
        state.effects.extend(effect.map(|effect| effect.as_str().into()));
        let sound = rules.parting_sound.iter().cloned();
        state.sounds.extend(sound.map(|sound| UnitSound::Played {
            sound,
            is_near: false,
        }));
    }
}
