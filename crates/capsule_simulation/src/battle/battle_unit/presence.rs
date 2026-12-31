use super::BattleUnit;
use crate::battle::{BattleError, BattleRules};
use crate::unit::{DepartureState, GlowManner, GlowRequest};

/// How a unit appears and leaves.
impl BattleUnit {
    /// Goes on appearing, then lets the moment nothing can hit the unit pass.
    pub(super) fn appear(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        let is_played = self.spawn.mind.is_none();
        let state = self.scope.unit_mut();
        let mut has_grown = false;
        match &mut state.arrival {
            Some(arrival) => {
                let glow = arrival.next_glow().cloned();
                state.glows.extend(glow.map(|glow| GlowRequest {
                    glow,
                    manner: GlowManner::AtOnce,
                }));
                let was_growing = arrival.is_growing();
                let appears = arrival.advance(self.is_awaited);
                let is_new = !arrival.is_change();
                has_grown = is_new && was_growing && !(appears && arrival.is_growing());
                if !appears {
                    state.arrival = None;
                    state.safe_ticks = if is_played && is_new {
                        rules.definition.force.safe_ticks
                    } else {
                        0
                    };
                }
            }
            None => state.safe_ticks = state.safe_ticks.saturating_sub(1),
        }
        if has_grown {
            rules.on_arrival.apply(&rules.engine, &mut self.scope)?;
        }
        Ok(())
    }

    /// Goes on leaving, once its action has asked for it, until the unit is away.
    pub(super) fn depart(&mut self, rules: &BattleRules) {
        let state = self.scope.unit_mut();
        let starts = std::mem::take(&mut state.leaves) && state.departure.is_none();
        if let Some(exchange) = rules.definition.exchange.as_ref().filter(|_| starts) {
            state.departure = Some(DepartureState::new(exchange.departure.clone()));
        }
        let Some(departure) = &mut state.departure else {
            return;
        };
        let glow = departure.next_glow().cloned();
        state.glows.extend(glow.map(|glow| GlowRequest {
            glow,
            manner: GlowManner::AtOnce,
        }));
        if !departure.advance() {
            state.is_gone = true;
        }
    }
}
