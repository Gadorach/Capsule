use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::ShotChangeDefinition;
use capsule_content::definition::behaviour::EndCause;
use capsule_content::definition::borg::combat::ShotChange;
use glam::Vec3;

use super::Projectile;
use crate::battle::projectile::projectile_phase::ProjectilePhase;
use crate::battle::projectile::{Launch, Leaving, ProjectileHost, Shove, Surroundings};
use crate::unit::UnitId;

/// Hit points under which nothing is left of what can be destroyed.
const LEAST_HEALTH: f32 = 1.0;

/// What a projectile does to what it meets, and what that does to it.
impl Projectile {
    /// What the radius of its hits is multiplied by, at both ends of its passage.
    pub(in crate::battle) fn hit_scales(&self) -> (f32, f32) {
        let definition = self.definition();
        let is_beam = definition.is_some_and(|definition| definition.beam.is_some());
        let strike_size = definition.and_then(|definition| definition.strike_size);
        if self.ray.is_some() {
            (self.shape.width, self.shape.width)
        } else if is_beam {
            // The width of a beam is only the one of its piece.
            (self.scale, self.scale)
        } else if let Some(size) = strike_size.filter(|_| !self.alteration.has_resized()) {
            (size * self.scale, size * self.scale)
        } else {
            (self.previous_shape.width, self.shape.width)
        }
    }

    /// Whether it strikes what it meets.
    pub(in crate::battle) fn can_strike(&self) -> bool {
        self.meets_things() && !self.is_harmless
    }

    /// Lets it strike anew what it is in when it is time to.
    pub(in crate::battle) fn go_on_striking(&mut self) {
        if self.can_strike() {
            let parts = self.profile.swing(&self.swing.name);
            self.swing.go_on(parts, &self.profile.borg.strikes);
        }
    }

    /// Whether it touches what it meets, even when it does not strike it.
    pub(super) fn meets_things(&self) -> bool {
        match &self.ray {
            Some(ray) => ray.strikes && !self.is_gone(),
            None => self.phase == ProjectilePhase::Flying,
        }
    }

    /// Comes back to where it has touched something, unless its unit holds it.
    pub(in crate::battle) fn recoil(&mut self, movement: Vec3) {
        if self.ray.is_none() {
            self.position += movement;
        }
    }

    /// Stops it where it is, once it has struck something.
    pub(in crate::battle) fn stop(&mut self, contact: Vec3) {
        let remains = match self.definition() {
            Some(definition) if definition.bursts_at_contact => {
                self.remains(contact, &definition.bursts_into)
            }
            Some(definition) => self.remains(self.position, &definition.bursts_into),
            None => Vec::new(),
        };
        self.finish(EndCause::Strikes, ProjectilePhase::Arriving, remains);
    }

    /// Notes that it has struck something, which guards what is behind it or not, `host` being the unit it is.
    pub(in crate::battle) fn note_strike(
        &mut self,
        contact: Vec3,
        is_guarded: bool,
        host: Option<ProjectileHost>,
    ) {
        self.has_struck = true;
        self.has_met_guard |= is_guarded;
        self.contact.get_or_insert(contact);
        self.host = self.host.or(host);
    }

    /// The first unit it has struck.
    pub(in crate::battle) fn host(&self) -> Option<UnitId> {
        self.host.map(|host| host.unit)
    }

    /// Learns where the unit it has struck is now.
    pub(in crate::battle) const fn follow_host(&mut self, host: ProjectileHost) {
        self.host = Some(host);
    }

    /// Whether something can strike it, which it does not need to strike anything for.
    pub(in crate::battle) fn can_be_struck(&self) -> bool {
        self.meets_things() && !self.is_safe
    }

    /// Notes that something of the stage is what it has struck.
    pub(in crate::battle) const fn note_obstacle(&mut self) {
        self.has_struck_obstacle = true;
    }

    /// Notes the unit it has just struck, on a joint, unless something guarded it.
    pub(in crate::battle) fn note_unit(&mut self, unit: UnitId, joint: Option<usize>) {
        self.dealings.note_strike(unit, joint);
    }

    /// The unit it holds.
    #[must_use]
    pub fn held_unit(&self) -> Option<UnitId> {
        self.dealings.held_unit()
    }

    /// Whether what it does needs to see the units.
    pub(in crate::battle) fn sees_units(&self) -> bool {
        self.conduct.sees_units()
    }

    // Both exits from the stock laid phase require a call. Its tick only
    // reads its owner's joint, the wire and the floor. An earlier projectile
    // of this owner can change the call list, so keep the full snapshot then.
    pub(in crate::battle) fn waits_for_call(&self) -> bool {
        self.conduct.waits_for_call()
    }

    pub(in crate::battle) fn waits_for_ally(&self) -> bool {
        self.conduct.waits_for_ally()
    }

    /// Lets it see the units as long as it acts.
    pub(in crate::battle) fn look_around(&mut self, around: Arc<Surroundings>) {
        self.dealings.look_around(around);
    }

    /// Lets it see them no more, and takes the pushes it has given them.
    pub(in crate::battle) fn look_away(&mut self) -> Vec<Shove> {
        self.dealings.look_away()
    }

    /// Its unit and the one it holds, when it has given a push to both.
    pub(in crate::battle) fn pulled_pair(&self, given: &[Shove]) -> Option<[UnitId; 2]> {
        let pair = [self.owner, self.held_unit()?];
        let is_pushed = |unit: &UnitId| given.iter().any(|shove| shove.unit == *unit);
        pair.iter().all(is_pushed).then_some(pair)
    }

    /// Forgets what it has struck and what has happened to it.
    pub(in crate::battle::projectile) const fn forget_strikes(&mut self) {
        self.dealings.forget_strike();
        self.has_struck = false;
        self.contact = None;
        self.has_met_guard = false;
        self.has_struck_obstacle = false;
        self.is_swallowed = false;
        self.is_struck = false;
        self.is_renewed = false;
    }

    /// Starts to change as a field makes it do.
    pub(in crate::battle) fn change(
        &mut self,
        changes: &[ShotChange],
        rules: &BTreeMap<ShotChange, ShotChangeDefinition>,
    ) {
        let size = self.scale;
        for &change in changes {
            if let Some(rule) = rules.get(&change) {
                self.alteration.begin(change, rule, self.speed, size);
            }
        }
    }

    /// Size that decides how strong its hits are.
    pub(in crate::battle) fn strength(&self) -> f32 {
        if self.alteration.has_resized() {
            self.shape.width
        } else {
            self.scale
        }
    }

    /// Whether it has lost all its hit points.
    pub(super) fn is_destroyed(&self) -> bool {
        self.health.is_some_and(|health| health < LEAST_HEALTH)
    }

    /// Loses hit points, if it has some.
    pub(in crate::battle) fn withstand(&mut self, damage: f32) {
        self.is_struck = true;
        if let Some(health) = &mut self.health {
            *health -= damage;
        }
    }

    /// Gets all its hit points back instead of letting its unit shoot another one, and tells whether it does.
    pub(in crate::battle) fn renew(&mut self, launch: &Launch) -> bool {
        let is_same = self.owner == launch.owner && self.name == launch.name;
        let Some(definition) = self.definition() else {
            return false;
        };
        let full = definition.health;
        if !definition.renews || !is_same || self.is_gone() || self.is_destroyed() {
            return false;
        }
        self.health = full;
        self.is_renewed = true;
        true
    }

    /// Ends its flight and leaves something in its place, unless what it does goes on.
    ///
    /// A ray only ends when its unit lets it go.
    pub(super) fn finish(&mut self, cause: EndCause, phase: ProjectilePhase, remains: Vec<Leaving>) {
        if self.ray.is_some() || self.conduct.endures(cause) {
            return;
        }
        self.left.extend(remains);
        self.end(phase);
    }

    /// Ends its flight in the way of a beam, the other ones being gone at once.
    pub(super) fn end(&mut self, phase: ProjectilePhase) {
        let is_beam = self
            .definition()
            .is_some_and(|definition| definition.beam.is_some());
        self.phase = if is_beam { phase } else { ProjectilePhase::Gone };
    }

    /// What it leaves at a place.
    pub(super) fn remains(&self, place: Vec3, names: &BTreeMap<String, String>) -> Vec<Leaving> {
        let names = names.values();
        names.map(|name| Leaving::at(self, place, name.into())).collect()
    }
}
