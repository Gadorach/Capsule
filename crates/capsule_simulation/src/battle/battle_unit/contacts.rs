use capsule_content::definition::borg::CarryRule;
use glam::{Affine3A, Vec3};

use super::BattleUnit;
use crate::arena::StandingPlatform;
use crate::battle::projectile::Shove;
use crate::contact::ConvexVolume;
use crate::unit::{Carrier, CarrierId, UnitId};

/// What touches a unit and moves it.
impl BattleUnit {
    /// Moves the unit as something pushes it, whatever the stage does to it then.
    pub(in crate::battle) fn push(&mut self, movement: Vec3) {
        if movement == Vec3::ZERO {
            return;
        }
        self.scope.unit_mut().position += movement;
        std::sync::Arc::make_mut(&mut self.pose).shift(movement);
        self.hanging.shift(movement);
        self.streaming.shift(movement);
        self.is_displaced = true;
    }

    /// The parts of its body the others can stand on, if it has any, lets them and still fights.
    ///
    /// One that carries only while it is large does from `least_bulk`.
    pub(in crate::battle) fn carrier(&self, id: UnitId, least_bulk: f32) -> Option<Carrier> {
        if !self.carries(least_bulk) {
            return None;
        }
        let borg = &self.profile().borg;
        let size = self.state().size;
        let platforms = borg.carry_volumes.iter().map(|volume| {
            [&self.previous_pose, &self.pose]
                .map(|pose| StandingPlatform::new(volume, &pose.volume_axes(volume.joint), size))
        });
        Carrier::new(CarrierId::Unit(id), platforms)
    }

    /// The parts of its body the shadows of what is over it lie on: those that push, and those that carry while it carries.
    pub(in crate::battle) fn shaded_volumes(&self, least_bulk: f32) -> Vec<ConvexVolume> {
        if !self.is_solid() {
            return Vec::new();
        }
        let borg = &self.profile().borg;
        let size = self.state().size;
        let platforms = &borg.carry_volumes;
        let pushing = borg.push_volumes.iter().filter(|part| !platforms.contains(part));
        let carrying = platforms.iter().filter(|_| self.carries(least_bulk));
        let solids = self.solids().filter(|solid| solid.pushes || solid.carries);
        pushing
            .chain(carrying)
            .chain(solids.map(|solid| &solid.volume))
            .map(|part| ConvexVolume::new(part, &self.pose.volume_axes(part.joint), size))
            .collect()
    }

    /// Height of the top of what carries it, unless it stands on the floor of the stage or on nothing.
    pub(in crate::battle) fn carrier_height(&self) -> Option<f32> {
        let state = self.state();
        state
            .stands_on_carrier()
            .then(|| state.position.y - self.body().footing().unwrap_or_default())
    }

    /// Whether the others can stand on it.
    fn carries(&self, least_bulk: f32) -> bool {
        let body = &self.profile().borg.body;
        let lets_them = match body.carries {
            CarryRule::Large => body.bulk * self.state().size >= least_bulk,
            CarryRule::Always => true,
            CarryRule::Never => false,
        };
        lets_them && self.is_fighting()
    }

    /// How it has moved in this tick: the transform of its whole body, and its turn in degrees.
    pub(in crate::battle) fn last_shift(&self) -> (Affine3A, f32) {
        if self.is_still {
            return (Affine3A::IDENTITY, 0.0);
        }
        let shift = self.pose.placement * self.previous_pose.placement.inverse();
        (shift, self.previous_facing.turn_to(self.state().facing))
    }

    /// Takes the unit along with the one it stands on, whose last shift this is.
    pub(in crate::battle) fn follow(&mut self, (shift, turn): (Affine3A, f32)) {
        let start = self.state().position;
        self.push(shift.transform_point3(start) - start);
        let state = self.scope.unit_mut();
        state.facing = state.facing.turned(turn);
        let centre = state.position;
        std::sync::Arc::make_mut(&mut self.pose).turn(centre, turn);
    }

    /// Notes that what the unit stood on does not carry it any more.
    pub(in crate::battle) fn get_off(&mut self) {
        self.scope.unit_mut().ride = None;
    }

    /// Forgets the last contacts with the bodies of the other units.
    pub(in crate::battle) fn leave_others(&mut self) {
        let unit = self.scope.unit_mut();
        unit.was_touching_target |= std::mem::take(&mut unit.touches_target);
        unit.touches_obstacle = false;
        unit.touched_units.clear();
        unit.crowding = Vec3::ZERO;
    }

    /// Notes a contact with something that stands on the stage, which has moved the unit.
    pub(in crate::battle) fn lean_on_obstacle(&mut self, movement: Vec3) {
        let unit = self.scope.unit_mut();
        unit.touches_obstacle = true;
        unit.crowding += movement;
    }

    /// Notes a contact with something that has been shot, which has moved the unit.
    pub(in crate::battle) fn lean_on_shot(&mut self, movement: Vec3) {
        self.scope.unit_mut().crowding += movement;
    }

    /// Notes a contact with the body of another unit, which has moved the unit.
    pub(in crate::battle) fn lean_on(&mut self, other: UnitId, movement: Vec3) {
        let unit = self.scope.unit_mut();
        let target = unit.target.and_then(|target| target.as_unit());
        unit.touches_target |= target == Some(other);
        if !unit.touched_units.contains(&other) {
            unit.touched_units.push(other);
        }
        unit.crowding += movement;
    }

    /// Lets something that has been shot push the unit in its next movement.
    pub(in crate::battle) fn take_shove(&mut self, shove: &Shove) {
        let unit = self.scope.unit_mut();
        unit.outside_push.add(shove.movement, shove.lifts);
        unit.speed = shove.speed.unwrap_or(unit.speed);
        unit.vertical_speed = shove.vertical_speed.unwrap_or(unit.vertical_speed);
    }

    /// Moves the unit as what has been shot has pushed it since its last movement.
    pub(super) fn follow_outside_push(&mut self) {
        let push = std::mem::take(&mut self.scope.unit_mut().outside_push);
        if self.is_fighting() {
            self.push(push.movement);
        }
    }
}
